//! 0.12's match and social features end to end: settings kept with the
//! account, direct messages between friends, what friends are doing, the
//! spectators' chat, the chat kept to the quick phrases, the rating at
//! stake and the advanced statistics.

use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use snook_legend_proto::activity::Activity;
use snook_legend_proto::analysis::{ShotAnalysis, Tally};
use snook_legend_proto::{ClientMsg, PROTOCOL_VERSION, Rules, ServerMsg, parse_server};
use snook_legend_server::lounge::Settings;
use snook_legend_server::store::Store;
use snook_legend_server::{Config, Server, serve};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const PASSWORD: &str = "secret123";

async fn start() -> (String, Arc<Server>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let settings = Settings { max_connections_per_ip: 100, ..Settings::default() };
    let config = Config { bind: addr, settings, ..Config::default() };
    let server = Server::with_store(config, Store::memory()).await;
    tokio::spawn(serve(listener, server.clone()));
    (format!("ws://{addr}/ws"), server)
}

struct Client {
    ws: Ws,
}

impl Client {
    async fn connect(url: &str) -> Client {
        Client::connect_as(url, PROTOCOL_VERSION).await
    }

    /// A game that speaks protocol `version` (an older one).
    async fn connect_as(url: &str, version: u32) -> Client {
        let (ws, _) = connect_async(url).await.unwrap();
        let mut c = Client { ws };
        c.send(ClientMsg::Hello { version, rules: Rules::Brazilian, client: Default::default() })
            .await;
        c
    }

    /// Everything the server has sent so far (the answer to a ping comes
    /// after it, and after whatever this game asked before).
    async fn so_far(&mut self) -> Vec<ServerMsg> {
        self.send(ClientMsg::Ping).await;
        self.until("pong", |m| matches!(m, ServerMsg::Pong)).await.0
    }

    async fn send(&mut self, msg: ClientMsg) {
        self.ws.send(Message::Text(msg.to_json().into())).await.unwrap();
    }

    /// Reads messages until one matches `pred`.
    async fn expect<F: Fn(&ServerMsg) -> bool>(&mut self, what: &str, pred: F) -> ServerMsg {
        self.until(what, pred).await.1
    }

    /// Reads messages until one matches `pred`: those before it, and it.
    async fn until<F: Fn(&ServerMsg) -> bool>(
        &mut self,
        what: &str,
        pred: F,
    ) -> (Vec<ServerMsg>, ServerMsg) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        let mut before = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            let msg = tokio::time::timeout(left, self.ws.next())
                .await
                .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
                .expect("connection closed")
                .unwrap();
            if let Message::Text(t) = msg {
                let m = parse_server(t.as_str()).unwrap();
                if pred(&m) {
                    return (before, m);
                }
                before.push(m);
            }
        }
    }

    async fn register_as(url: &str, name: &str, minor: Option<bool>) -> (Client, String) {
        let mut c = Client::connect(url).await;
        c.send(ClientMsg::Register {
            username: name.into(),
            password: PASSWORD.into(),
            country: "BR".into(),
            minor,
        })
        .await;
        let ServerMsg::AuthOk { token, .. } =
            c.expect("auth", |m| matches!(m, ServerMsg::AuthOk { .. })).await
        else {
            unreachable!()
        };
        (c, token)
    }

    /// An adult (their chat is on).
    async fn register(url: &str, name: &str) -> (Client, String) {
        Client::register_as(url, name, Some(false)).await
    }

    async fn resume(url: &str, token: &str) -> Client {
        Client::resume_as(url, token, PROTOCOL_VERSION).await
    }

    /// Signs in again with a game of protocol `version`.
    async fn resume_as(url: &str, token: &str, version: u32) -> Client {
        let mut c = Client::connect_as(url, version).await;
        c.send(ClientMsg::Resume { token: token.into() }).await;
        c.expect("auth", |m| matches!(m, ServerMsg::AuthOk { .. })).await;
        c
    }
}

/// Whether `m` tells how messages fare (a receipt, "typing…").
fn is_receipt(m: &ServerMsg) -> bool {
    matches!(m, ServerMsg::DmStatus { .. } | ServerMsg::DmTyping { .. })
}

/// `a` and `b` become friends.
async fn befriend(a: &mut Client, b: &mut Client, a_name: &str, b_name: &str) {
    a.send(ClientMsg::FriendRequest { username: b_name.into() }).await;
    b.expect("request", |m| matches!(m, ServerMsg::FriendRequestReceived { .. })).await;
    b.send(ClientMsg::FriendAnswer { username: a_name.into(), accept: true }).await;
    for c in [a, b] {
        c.expect(
            "friends",
            |m| matches!(m, ServerMsg::Friends { friends, .. } if !friends.is_empty()),
        )
        .await;
    }
}

/// `a` invites `b` and the game starts; returns `a`'s start message.
async fn play(
    a: &mut Client,
    b: &mut Client,
    b_name: &str,
    a_name: &str,
    rated: bool,
) -> ServerMsg {
    a.send(ClientMsg::Invite { to: b_name.into(), rated, rules: Rules::Brazilian }).await;
    b.expect("invite", |m| matches!(m, ServerMsg::Invited { .. })).await;
    b.send(ClientMsg::AnswerInvite { from: a_name.into(), accept: true }).await;
    b.expect("started b", |m| matches!(m, ServerMsg::MatchStarted { .. })).await;
    a.expect("started a", |m| matches!(m, ServerMsg::MatchStarted { .. })).await
}

fn error_text(m: &ServerMsg) -> &str {
    match m {
        ServerMsg::Error { message } => message,
        other => panic!("not an error: {other:?}"),
    }
}

#[tokio::test]
async fn settings_follow_the_account() {
    let (url, _) = start().await;
    let (mut ana, token) = Client::register(&url, "ana").await;
    let data = r#"{"guide":"Short","mute_chat":"true"}"#;
    ana.send(ClientMsg::SaveSettings { data: data.into() }).await;
    let ServerMsg::SettingsSaved { updated_at } =
        ana.expect("saved", |m| matches!(m, ServerMsg::SettingsSaved { .. })).await
    else {
        unreachable!()
    };
    // Not JSON, or too big: not kept.
    ana.send(ClientMsg::SaveSettings { data: "guide = Short".into() }).await;
    ana.expect("refused", |m| matches!(m, ServerMsg::Error { .. })).await;
    let big = format!(r#"{{"x":"{}"}}"#, "a".repeat(9000));
    ana.send(ClientMsg::SaveSettings { data: big }).await;
    ana.expect("refused", |m| matches!(m, ServerMsg::Error { .. })).await;
    drop(ana);
    // Signing in (on another computer): the settings come.
    let mut ana = Client::connect(&url).await;
    ana.send(ClientMsg::Resume { token }).await;
    let ServerMsg::Settings { data: got, updated_at: at } =
        ana.expect("settings", |m| matches!(m, ServerMsg::Settings { .. })).await
    else {
        unreachable!()
    };
    assert_eq!((got.as_str(), at), (data, updated_at));
}

#[tokio::test]
async fn friends_send_each_other_messages() {
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut bob, bob_token) = Client::register(&url, "bob").await;
    befriend(&mut ana, &mut bob, "ana", "bob").await;
    ana.send(ClientMsg::DmSend { to: "Bob".into(), text: "  hi bob  ".into(), reply_to: None })
        .await;
    let ServerMsg::Dm { message: sent } =
        ana.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(
        (sent.from.as_str(), sent.to.as_str(), sent.text.as_str()),
        ("ana", "bob", "hi bob")
    );
    let ServerMsg::Dm { message } = bob.expect("got", |m| matches!(m, ServerMsg::Dm { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(message, sent);
    // An answer quotes the message; one to a message of another
    // conversation (or to none) is a plain message.
    bob.send(ClientMsg::DmSend { to: "ana".into(), text: "hey".into(), reply_to: Some(sent.id) })
        .await;
    let ServerMsg::Dm { message } = ana.expect("got", |m| matches!(m, ServerMsg::Dm { .. })).await
    else {
        unreachable!()
    };
    let quote = message.reply.expect("it answers");
    assert_eq!((quote.id, quote.from.as_str(), quote.text.as_str()), (sent.id, "ana", "hi bob"));
    bob.send(ClientMsg::DmSend { to: "ana".into(), text: "no one's".into(), reply_to: Some(9999) })
        .await;
    let ServerMsg::Dm { message } = ana.expect("got", |m| matches!(m, ServerMsg::Dm { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(message.reply, None);
    // Offline, it waits: the list after signing in says it's unread.
    drop(bob);
    tokio::time::sleep(Duration::from_millis(200)).await;
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "are you there?".into(), reply_to: None })
        .await;
    ana.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await;
    let mut bob = Client::connect(&url).await;
    bob.send(ClientMsg::Resume { token: bob_token }).await;
    let ServerMsg::DmThreads { threads } =
        bob.expect("threads", |m| matches!(m, ServerMsg::DmThreads { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(threads.len(), 1);
    assert_eq!((threads[0].with.as_str(), threads[0].unread), ("ana", 2));
    assert_eq!(threads[0].last.text, "are you there?");
    bob.send(ClientMsg::DmHistory { with: "ana".into(), before: None }).await;
    let ServerMsg::DmHistory { with, messages, more, .. } =
        bob.expect("history", |m| matches!(m, ServerMsg::DmHistory { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(with, "ana");
    assert!(!more);
    let texts: Vec<&str> = messages.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, ["hi bob", "hey", "no one's", "are you there?"], "oldest first");
    bob.send(ClientMsg::DmRead { with: "ana".into() }).await;
    bob.send(ClientMsg::DmThreads).await;
    let ServerMsg::DmThreads { threads } =
        bob.expect("threads", |m| matches!(m, ServerMsg::DmThreads { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(threads[0].unread, 0);
    // A block ends it (either way), without saying why.
    bob.send(ClientMsg::Block { username: "ana".into() }).await;
    bob.expect("friends", |m| matches!(m, ServerMsg::Friends { .. })).await;
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "?".into(), reply_to: None }).await;
    let m = ana.expect("refused", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert_eq!(error_text(&m), snook_legend_server::dm::CANT_WRITE);
}

/// Adults who aren't friends write to each other: a few messages until
/// the other answers, and not to someone who takes messages from friends
/// only.
#[tokio::test]
async fn players_who_arent_friends_write_to_each_other() {
    use snook_legend_proto::dm::UNANSWERED;
    use snook_legend_server::dm::{THEIR_FRIENDS_ONLY, WAIT_FOR_ANSWER};
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut bob, _) = Client::register(&url, "bob").await;
    for k in 0..UNANSWERED {
        ana.send(ClientMsg::DmSend { to: "bob".into(), text: format!("hi {k}"), reply_to: None })
            .await;
        ana.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await;
    }
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "hello?".into(), reply_to: None }).await;
    let m = ana.expect("waits", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert_eq!(error_text(&m), WAIT_FOR_ANSWER);
    // Bob got them, and answers: the conversation goes on.
    bob.expect("got", |m| matches!(m, ServerMsg::Dm { message } if message.text == "hi 2")).await;
    bob.send(ClientMsg::DmSend { to: "ana".into(), text: "hey".into(), reply_to: None }).await;
    bob.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await;
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "hello!".into(), reply_to: None }).await;
    ana.expect("kept", |m| matches!(m, ServerMsg::Dm { message } if message.text == "hello!"))
        .await;
    // Cid takes messages from friends only (Settings → Game).
    let (mut cid, _) = Client::register(&url, "cid").await;
    let data = r#"{"messages_from_anyone":"false"}"#;
    cid.send(ClientMsg::SaveSettings { data: data.into() }).await;
    cid.expect("saved", |m| matches!(m, ServerMsg::SettingsSaved { .. })).await;
    // (Bob writes: Ana has written as quickly as she may for a while.)
    bob.send(ClientMsg::DmSend { to: "cid".into(), text: "hi".into(), reply_to: None }).await;
    let m = bob.expect("friends only", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert_eq!(error_text(&m), THEIR_FRIENDS_ONLY);
    befriend(&mut bob, &mut cid, "bob", "cid").await;
    bob.send(ClientMsg::DmSend { to: "cid".into(), text: "hi".into(), reply_to: None }).await;
    bob.expect("a friend's", |m| matches!(m, ServerMsg::Dm { .. })).await;
    // Nobody by that name.
    bob.send(ClientMsg::DmSend { to: "nobody".into(), text: "hi".into(), reply_to: None }).await;
    let m = bob.expect("no one", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert_eq!(error_text(&m), snook_legend_server::dm::NO_SUCH_PLAYER);
}

/// Minors write to their friends only, and only friends write to them.
#[tokio::test]
async fn minors_write_to_friends_only() {
    use snook_legend_server::dm::{CANT_WRITE, FRIENDS_ONLY};
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut kid, _) = Client::register_as(&url, "kid", Some(true)).await;
    // A parent turned the chat on (not kept to the quick phrases).
    kid.send(ClientMsg::AllowChat { allowed: true, phrases_only: Some(false) }).await;
    kid.expect("age", |m| matches!(m, ServerMsg::Age { .. })).await;
    kid.send(ClientMsg::DmSend { to: "ana".into(), text: "hi".into(), reply_to: None }).await;
    let m = kid.expect("refused", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert_eq!(error_text(&m), FRIENDS_ONLY);
    ana.send(ClientMsg::DmSend { to: "kid".into(), text: "hi".into(), reply_to: None }).await;
    let m = ana.expect("refused", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert_eq!(error_text(&m), CANT_WRITE, "their age isn't given away");
    befriend(&mut ana, &mut kid, "ana", "kid").await;
    kid.send(ClientMsg::DmSend { to: "ana".into(), text: "hi".into(), reply_to: None }).await;
    kid.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await;
}

/// Other sites' links go between adult friends only, lit; to anyone else
/// (a minor friend, an adult who isn't a friend) only the game's own, and
/// shorteners to no one.
#[tokio::test]
async fn links_go_between_adult_friends() {
    use snook_legend_proto::moderation::TextRefusal;
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut bob, _) = Client::register(&url, "bob").await;
    let refused = |m: &ServerMsg| matches!(m, ServerMsg::TextRefused { .. });
    let link = |host: &str, shortened| TextRefusal::Link { host: host.into(), shortened };
    // Not friends yet: the game's own only.
    ana.send(ClientMsg::DmSend {
        to: "bob".into(),
        text: "youtube.com/watch?v=x".into(),
        reply_to: None,
    })
    .await;
    let ServerMsg::TextRefused { refusal, .. } = ana.expect("refused", refused).await else {
        unreachable!()
    };
    assert_eq!(refusal, link("youtube.com", false));
    ana.send(ClientMsg::DmSend {
        to: "bob".into(),
        text: "snooklegend.app/ranking".into(),
        reply_to: None,
    })
    .await;
    let ServerMsg::Dm { message } = ana.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(message.links, ["snooklegend.app/ranking"]);
    // Friends: other sites' go, lit for both; a shortener doesn't.
    befriend(&mut ana, &mut bob, "ana", "bob").await;
    let text = "look https://youtube.com/watch?v=x and snooklegend.app";
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: text.into(), reply_to: None }).await;
    let ServerMsg::Dm { message } =
        bob.expect("got", |m| matches!(m, ServerMsg::Dm { message } if message.text == text)).await
    else {
        unreachable!()
    };
    assert_eq!(message.links, ["https://youtube.com/watch?v=x", "snooklegend.app"]);
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "bit.ly/x".into(), reply_to: None }).await;
    let ServerMsg::TextRefused { refusal, .. } = ana.expect("refused", refused).await else {
        unreachable!()
    };
    assert_eq!(refusal, link("bit.ly", true));
    // The conversation's history lights them too.
    bob.send(ClientMsg::DmHistory { with: "ana".into(), before: None }).await;
    let ServerMsg::DmHistory { messages, .. } =
        bob.expect("history", |m| matches!(m, ServerMsg::DmHistory { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(messages.last().map(|m| m.links.len()), Some(2));
    // A minor friend: the game's own only, either way.
    let (mut kid, _) = Client::register_as(&url, "kid", Some(true)).await;
    kid.send(ClientMsg::AllowChat { allowed: true, phrases_only: Some(false) }).await;
    kid.expect("age", |m| matches!(m, ServerMsg::Age { .. })).await;
    befriend(&mut ana, &mut kid, "ana", "kid").await;
    for (from, to) in [(&mut ana, "kid"), (&mut kid, "ana")] {
        from.send(ClientMsg::DmSend { to: to.into(), text: "site.com".into(), reply_to: None })
            .await;
        let ServerMsg::TextRefused { refusal, .. } = from.expect("refused", refused).await else {
            unreachable!()
        };
        assert_eq!(refusal, link("site.com", false));
    }
}

/// A 0.11 game (protocol 24) has no direct messages: it isn't sent them
/// (they wait for when the player updates).
#[tokio::test]
async fn old_games_are_not_sent_messages() {
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut bob, bob_token) = Client::register(&url, "bob").await;
    befriend(&mut ana, &mut bob, "ana", "bob").await;
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "hi".into(), reply_to: None }).await;
    ana.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await;
    drop(bob);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (ws, _) = connect_async(&url).await.unwrap();
    let mut old = Client { ws };
    old.send(ClientMsg::Hello { version: 24, rules: Rules::Brazilian, client: Default::default() })
        .await;
    old.send(ClientMsg::Resume { token: bob_token }).await;
    old.expect("auth", |m| matches!(m, ServerMsg::AuthOk { .. })).await;
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "there?".into(), reply_to: None }).await;
    let ServerMsg::Dm { message } = ana.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await
    else {
        unreachable!()
    };
    assert!(!message.delivered, "his game has no messages to show it");
    tokio::time::sleep(Duration::from_millis(300)).await;
    old.send(ClientMsg::Ping).await;
    let (before, _) = old.until("pong", |m| matches!(m, ServerMsg::Pong)).await;
    let dms = before
        .iter()
        .filter(|m| matches!(m, ServerMsg::Dm { .. } | ServerMsg::DmThreads { .. }))
        .count();
    assert_eq!(dms, 0, "{before:?}");
    // Nor did what waited reach it as it signed in.
    let heard = ana.so_far().await;
    assert!(!heard.iter().any(is_receipt), "{heard:?}");
}

/// A message says when it reached the other player's game (at once, or as
/// they sign in) and when they read it, and the one who wrote it is told
/// as it happens; the conversation and the list say whether the other is
/// online (and a friend's, when they were last).
#[tokio::test]
async fn messages_say_when_they_are_delivered_and_read() {
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut bob, bob_token) = Client::register(&url, "bob").await;
    befriend(&mut ana, &mut bob, "ana", "bob").await;
    // Bob is online: it reaches him at once.
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "hi".into(), reply_to: None }).await;
    let ServerMsg::Dm { message: hi } =
        ana.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await
    else {
        unreachable!()
    };
    assert!(hi.delivered && !hi.read);
    bob.expect("got", |m| matches!(m, ServerMsg::Dm { message } if message.delivered)).await;
    // Offline, it waits until he signs in: then Ana is told.
    drop(bob);
    tokio::time::sleep(Duration::from_millis(200)).await;
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "are you there?".into(), reply_to: None })
        .await;
    let ServerMsg::Dm { message: there } =
        ana.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await
    else {
        unreachable!()
    };
    assert!(!there.delivered);
    let mut bob = Client::resume(&url, &bob_token).await;
    let m = ana.expect("delivered", |m| matches!(m, ServerMsg::DmStatus { .. })).await;
    assert_eq!(m, ServerMsg::DmStatus { with: "bob".into(), up_to: there.id, read: false });
    // His list: Ana as she is now, online.
    let ServerMsg::DmThreads { threads } =
        bob.expect("threads", |m| matches!(m, ServerMsg::DmThreads { .. })).await
    else {
        unreachable!()
    };
    let t = &threads[0];
    assert_eq!((t.with.as_str(), t.unread, t.online), ("ana", 2, true));
    assert!(t.last.delivered && !t.last.read);
    let player = t.player.as_ref().expect("the other player");
    assert_eq!((player.username.as_str(), player.country.as_str()), ("ana", "BR"));
    bob.send(ClientMsg::DmHistory { with: "ana".into(), before: None }).await;
    let ServerMsg::DmHistory { messages, online, last_seen, .. } =
        bob.expect("history", |m| matches!(m, ServerMsg::DmHistory { .. })).await
    else {
        unreachable!()
    };
    assert!(online && last_seen > 0, "a friend's");
    assert!(messages.iter().all(|m| m.delivered && !m.read), "{messages:?}");
    // He reads them: she is told, up to the newest.
    bob.send(ClientMsg::DmRead { with: "ana".into() }).await;
    let m = ana.expect("read", |m| matches!(m, ServerMsg::DmStatus { read: true, .. })).await;
    assert_eq!(m, ServerMsg::DmStatus { with: "bob".into(), up_to: there.id, read: true });
    ana.send(ClientMsg::DmHistory { with: "bob".into(), before: None }).await;
    let ServerMsg::DmHistory { messages, .. } =
        ana.expect("history", |m| matches!(m, ServerMsg::DmHistory { .. })).await
    else {
        unreachable!()
    };
    assert!(messages.iter().all(|m| m.delivered && m.read), "{messages:?}");
    // Nothing more to read: nothing more said.
    bob.send(ClientMsg::DmRead { with: "ana".into() }).await;
    bob.so_far().await;
    let heard = ana.so_far().await;
    assert!(!heard.iter().any(is_receipt), "{heard:?}");
    // Ana goes: the list and the conversation say so.
    drop(ana);
    tokio::time::sleep(Duration::from_millis(200)).await;
    bob.send(ClientMsg::DmThreads).await;
    let ServerMsg::DmThreads { threads } =
        bob.expect("threads", |m| matches!(m, ServerMsg::DmThreads { .. })).await
    else {
        unreachable!()
    };
    assert!(!threads[0].online);
    assert_eq!(threads[0].player.as_ref().map(|p| p.username.as_str()), Some("ana"));
    bob.send(ClientMsg::DmHistory { with: "ana".into(), before: None }).await;
    let ServerMsg::DmHistory { online, last_seen, .. } =
        bob.expect("history", |m| matches!(m, ServerMsg::DmHistory { .. })).await
    else {
        unreachable!()
    };
    assert!(!online && last_seen > 0);
}

/// "Typing…" goes to friends and to players with a conversation already,
/// a couple at a time, never past a block, and is never answered.
#[tokio::test]
async fn typing_shows_to_friends_and_conversations_only() {
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut bob, _) = Client::register(&url, "bob").await;
    let (mut cid, _) = Client::register(&url, "cid").await;
    befriend(&mut ana, &mut bob, "ana", "bob").await;
    // A friend sees it.
    ana.send(ClientMsg::DmTyping { to: "Bob".into() }).await;
    let m = bob.expect("typing", |m| matches!(m, ServerMsg::DmTyping { .. })).await;
    assert_eq!(m, ServerMsg::DmTyping { from: "ana".into() });
    // Someone who never wrote to her: she doesn't, and he hears nothing.
    cid.send(ClientMsg::DmTyping { to: "ana".into() }).await;
    let said = cid.so_far().await;
    assert!(!said.iter().any(|m| matches!(m, ServerMsg::Error { .. })), "{said:?}");
    let heard = ana.so_far().await;
    assert!(!heard.iter().any(is_receipt), "{heard:?}");
    // Once they have a conversation, she does.
    cid.send(ClientMsg::DmSend { to: "ana".into(), text: "hello".into(), reply_to: None }).await;
    ana.expect("got", |m| matches!(m, ServerMsg::Dm { .. })).await;
    cid.send(ClientMsg::DmTyping { to: "ana".into() }).await;
    let m = ana.expect("typing", |m| matches!(m, ServerMsg::DmTyping { .. })).await;
    assert_eq!(m, ServerMsg::DmTyping { from: "cid".into() });
    // (Online, but when he was last here is for friends to know.)
    ana.send(ClientMsg::DmHistory { with: "cid".into(), before: None }).await;
    let ServerMsg::DmHistory { online, last_seen, .. } =
        ana.expect("history", |m| matches!(m, ServerMsg::DmHistory { .. })).await
    else {
        unreachable!()
    };
    assert_eq!((online, last_seen), (true, 0));
    // A block stops it both ways, and what is read isn't told either.
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "hi".into(), reply_to: None }).await;
    bob.expect("got", |m| matches!(m, ServerMsg::Dm { .. })).await;
    bob.send(ClientMsg::Block { username: "ana".into() }).await;
    bob.expect("friends", |m| matches!(m, ServerMsg::Friends { .. })).await;
    bob.send(ClientMsg::DmRead { with: "ana".into() }).await;
    bob.send(ClientMsg::DmTyping { to: "ana".into() }).await;
    let said = bob.so_far().await;
    assert!(!said.iter().any(|m| matches!(m, ServerMsg::Error { .. })), "{said:?}");
    ana.send(ClientMsg::DmTyping { to: "bob".into() }).await;
    let said = ana.so_far().await;
    assert!(!said.iter().any(|m| is_receipt(m) || matches!(m, ServerMsg::Error { .. })));
    let heard = bob.so_far().await;
    assert!(!heard.iter().any(is_receipt), "{heard:?}");
    // A game that says it far too often: a couple get through, the rest
    // are dropped without a word.
    let (mut dan, _) = Client::register(&url, "dan").await;
    let (mut eve, _) = Client::register(&url, "eve").await;
    befriend(&mut dan, &mut eve, "dan", "eve").await;
    for _ in 0..6 {
        dan.send(ClientMsg::DmTyping { to: "eve".into() }).await;
    }
    let said = dan.so_far().await;
    assert!(!said.iter().any(|m| matches!(m, ServerMsg::Error { .. })), "{said:?}");
    let heard = eve.so_far().await;
    let typing = heard.iter().filter(|m| matches!(m, ServerMsg::DmTyping { .. })).count();
    assert_eq!(typing, 2, "{heard:?}");
}

/// A 0.12 game (protocol 25) has private messages, not their receipts nor
/// "typing…": it is sent neither (it would drop them as malformed), while
/// the newer game on the other side is still told what the older one did.
#[tokio::test]
async fn games_before_receipts_are_not_sent_them() {
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut bob, bob_token) = Client::register(&url, "bob").await;
    befriend(&mut ana, &mut bob, "ana", "bob").await;
    drop(bob);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut old = Client::resume_as(&url, &bob_token, 25).await;
    // It has messages: hers reach it.
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "hi".into(), reply_to: None }).await;
    let ServerMsg::Dm { message: hi } =
        ana.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await
    else {
        unreachable!()
    };
    assert!(hi.delivered);
    old.expect("got", |m| matches!(m, ServerMsg::Dm { .. })).await;
    // She types, and reads his answer: he isn't told.
    ana.send(ClientMsg::DmTyping { to: "bob".into() }).await;
    old.send(ClientMsg::DmSend { to: "ana".into(), text: "hey".into(), reply_to: None }).await;
    old.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await;
    ana.expect("got", |m| matches!(m, ServerMsg::Dm { .. })).await;
    ana.send(ClientMsg::DmRead { with: "bob".into() }).await;
    ana.so_far().await;
    // He reads hers: she is.
    old.send(ClientMsg::DmRead { with: "ana".into() }).await;
    let m = ana.expect("read", |m| matches!(m, ServerMsg::DmStatus { .. })).await;
    assert_eq!(m, ServerMsg::DmStatus { with: "bob".into(), up_to: hi.id, read: true });
    let got = old.so_far().await;
    assert!(!got.iter().any(is_receipt), "{got:?}");
    // What waited for him reaches it as it signs in: she is told.
    drop(old);
    tokio::time::sleep(Duration::from_millis(200)).await;
    ana.send(ClientMsg::DmSend { to: "bob".into(), text: "later?".into(), reply_to: None }).await;
    let ServerMsg::Dm { message: later } =
        ana.expect("kept", |m| matches!(m, ServerMsg::Dm { .. })).await
    else {
        unreachable!()
    };
    assert!(!later.delivered);
    let mut old = Client::resume_as(&url, &bob_token, 25).await;
    let m = ana.expect("delivered", |m| matches!(m, ServerMsg::DmStatus { .. })).await;
    assert_eq!(m, ServerMsg::DmStatus { with: "bob".into(), up_to: later.id, read: false });
    old.expect("threads", |m| matches!(m, ServerMsg::DmThreads { .. })).await;
    let got = old.so_far().await;
    assert!(!got.iter().any(is_receipt), "{got:?}");
}

#[tokio::test]
async fn messages_to_strangers_count_against_the_limit() {
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    // Each one costs database requests (who it is, the friends, the
    // blocks) before it is refused: past the burst the server stops asking.
    let mut errors = Vec::new();
    for _ in 0..8 {
        ana.send(ClientMsg::DmSend { to: "nobody".into(), text: "hi".into(), reply_to: None })
            .await;
        let m = ana.expect("refused", |m| matches!(m, ServerMsg::Error { .. })).await;
        errors.push(error_text(&m).to_string());
    }
    assert_eq!(errors[0], snook_legend_server::dm::NO_SUCH_PLAYER);
    assert_eq!(errors[7], snook_legend_server::dm::TOO_QUICKLY);
}

#[tokio::test]
async fn messages_follow_the_chat_rules() {
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    // Under 18, the chat off: they can be friends, not write.
    let (mut kid, _) = Client::register_as(&url, "kid", Some(true)).await;
    befriend(&mut ana, &mut kid, "ana", "kid").await;
    kid.send(ClientMsg::DmSend { to: "ana".into(), text: "hi".into(), reply_to: None }).await;
    let m = kid.expect("off", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert_eq!(error_text(&m), snook_legend_server::lounge::CHAT_OFF_FOR_MINORS);
    ana.send(ClientMsg::DmSend { to: "kid".into(), text: "hi".into(), reply_to: None }).await;
    let m = ana.expect("refused", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert_eq!(error_text(&m), snook_legend_server::dm::CANT_WRITE);
    // A parent turns the chat on, the quick phrases only.
    kid.send(ClientMsg::AllowChat { allowed: true, phrases_only: Some(true) }).await;
    let ServerMsg::Age { chat_allowed, phrases_only, .. } =
        kid.expect("age", |m| matches!(m, ServerMsg::Age { .. })).await
    else {
        unreachable!()
    };
    assert!(chat_allowed && phrases_only);
    kid.send(ClientMsg::DmSend {
        to: "ana".into(), text: "my address is…".into(), reply_to: None
    })
    .await;
    let m = kid.expect("phrases", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert_eq!(error_text(&m), snook_legend_server::lounge::PHRASES_ONLY);
    kid.send(ClientMsg::DmSend { to: "ana".into(), text: "Good game!".into(), reply_to: None })
        .await;
    ana.expect(
        "a phrase",
        |m| matches!(m, ServerMsg::Dm { message } if message.text == "Good game!"),
    )
    .await;
    // The lounge's chat too.
    kid.send(ClientMsg::Chat { text: "hello everyone".into() }).await;
    let m = kid.expect("phrases", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert_eq!(error_text(&m), snook_legend_server::lounge::PHRASES_ONLY);
    kid.send(ClientMsg::Chat { text: "Wow!".into() }).await;
    ana.expect("lounge", |m| matches!(m, ServerMsg::Chat { line } if line.text == "Wow!")).await;
    // A game before 0.12 turning the chat off and on leaves the choice.
    kid.send(ClientMsg::AllowChat { allowed: true, phrases_only: None }).await;
    let m = kid.expect("age", |m| matches!(m, ServerMsg::Age { .. })).await;
    assert!(matches!(m, ServerMsg::Age { phrases_only: true, .. }));
    kid.send(ClientMsg::AllowChat { allowed: true, phrases_only: Some(false) }).await;
    let m = kid.expect("age", |m| matches!(m, ServerMsg::Age { .. })).await;
    assert!(matches!(m, ServerMsg::Age { phrases_only: false, .. }));
    kid.send(ClientMsg::Chat { text: "hello everyone".into() }).await;
    ana.expect("free", |m| matches!(m, ServerMsg::Chat { line } if line.text == "hello everyone"))
        .await;
}

#[tokio::test]
async fn friends_see_what_each_other_does_and_spectators_chat_apart() {
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut bob, _) = Client::register(&url, "bob").await;
    let (mut cid, _) = Client::register(&url, "cid").await;
    let (mut dan, _) = Client::register(&url, "dan").await;
    befriend(&mut ana, &mut bob, "ana", "bob").await;
    befriend(&mut dan, &mut bob, "dan", "bob").await;
    // Ana plays Cid: Bob, her friend, is told, and can watch.
    play(&mut ana, &mut cid, "cid", "ana", false).await;
    let m = bob
        .expect("activity", |m| {
            matches!(m, ServerMsg::FriendActivity { activity: Activity::Playing { .. }, .. })
        })
        .await;
    let ServerMsg::FriendActivity { username, activity: Activity::Playing { opponent, .. } } = m
    else {
        unreachable!()
    };
    assert_eq!((username.as_str(), opponent.as_str()), ("ana", "cid"));
    // The friends list says it too.
    bob.send(ClientMsg::Friends).await;
    let ServerMsg::Friends { friends, .. } =
        bob.expect("friends", |m| matches!(m, ServerMsg::Friends { .. })).await
    else {
        unreachable!()
    };
    let ana_info = friends.iter().find(|f| f.player.username == "ana").unwrap();
    assert!(matches!(&ana_info.activity, Activity::Playing { opponent, .. } if opponent == "cid"));
    // Bob and Dan watch: Dan (Bob's friend) hears Bob is watching.
    bob.send(ClientMsg::Spectate { username: "ana".into() }).await;
    bob.expect("watching", |m| matches!(m, ServerMsg::MatchStarted { spectating: true, .. })).await;
    dan.expect("bob watches", |m| {
        matches!(m, ServerMsg::FriendActivity { username, activity: Activity::Watching { .. } } if username == "bob")
    })
    .await;
    dan.send(ClientMsg::Spectate { username: "bob".into() }).await;
    let m = dan.expect("not playing", |m| matches!(m, ServerMsg::Error { .. })).await;
    assert!(error_text(&m).contains("isn't playing"));
    // (Dan isn't Ana's friend; Bob is, and chats with the other watchers.)
    bob.send(ClientMsg::SpectatorChat { text: "what a break".into() }).await;
    let ServerMsg::SpectatorChat { line } =
        bob.expect("own line", |m| matches!(m, ServerMsg::SpectatorChat { .. })).await
    else {
        unreachable!()
    };
    assert_eq!((line.from.as_str(), line.text.as_str()), ("bob", "what a break"));
    // The players never see it: Cid's line comes, nothing before it does.
    cid.send(ClientMsg::MatchChat { text: "marker".into() }).await;
    for p in [&mut ana, &mut cid] {
        let (before, _) = p
            .until(
                "marker",
                |m| matches!(m, ServerMsg::MatchChat { line } if line.text == "marker"),
            )
            .await;
        assert!(!before.iter().any(|m| matches!(m, ServerMsg::SpectatorChat { .. })));
    }
    // Not watching: nothing to say there.
    dan.send(ClientMsg::SpectatorChat { text: "hi".into() }).await;
    dan.expect("refused", |m| matches!(m, ServerMsg::Error { .. })).await;
    // Bob stops: Dan hears he is back in the lounge.
    bob.send(ClientMsg::StopSpectating).await;
    dan.expect("bob in the lounge", |m| {
        matches!(m, ServerMsg::FriendActivity { username, activity: Activity::Lounge } if username == "bob")
    })
    .await;
}

#[tokio::test]
async fn a_rated_game_says_what_is_at_stake() {
    let (url, _) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut bob, _) = Client::register(&url, "bob").await;
    let ServerMsg::MatchStarted { stakes, .. } = play(&mut ana, &mut bob, "bob", "ana", true).await
    else {
        unreachable!()
    };
    // Two new players at 1200: half the provisional K each way.
    assert_eq!(stakes, Some([[12, -12], [12, -12]]));
    ana.send(ClientMsg::Resign).await;
    ana.expect("over", |m| matches!(m, ServerMsg::MatchEnded { .. })).await;
    bob.expect("over", |m| matches!(m, ServerMsg::MatchEnded { .. })).await;
    ana.send(ClientMsg::LeaveMatch).await;
    bob.send(ClientMsg::LeaveMatch).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    // A casual game says nothing of rating.
    let ServerMsg::MatchStarted { stakes, .. } =
        play(&mut ana, &mut bob, "bob", "ana", false).await
    else {
        unreachable!()
    };
    assert_eq!(stakes, None);
}

#[tokio::test]
async fn advanced_statistics_are_for_vip_members() {
    let (url, server) = start().await;
    let (mut ana, token) = Client::register(&url, "ana").await;
    ana.send(ClientMsg::AdvancedStats { rules: Rules::Brazilian }).await;
    let ServerMsg::AdvancedStats { stats } =
        ana.expect("stats", |m| matches!(m, ServerMsg::AdvancedStats { .. })).await
    else {
        unreachable!()
    };
    assert!(!stats.vip);
    assert_eq!(stats.mine, Default::default(), "no numbers without VIP");
    assert_eq!(stats.analysis, None, "nor the shot analysis");
    // VIP, with games analysed over two weeks.
    let id = server.store.user_by_name("ana").await.unwrap().unwrap().id;
    let now = snook_legend_server::now();
    server.store.set_vip(id, now + 3600, true).await.unwrap();
    let mut a = ShotAnalysis { games: 3, ..Default::default() };
    a.pockets[0] = Tally { attempts: 10, made: 7 };
    a.kinds[0] = Tally { attempts: 10, made: 7 };
    server.store.add_shot_analysis(id, &a).await.unwrap();
    let week = snook_legend_proto::advanced::week_of(now);
    server.store.add_shot_week(id, week - 1, 4, 1).await.unwrap();
    server.store.add_shot_week(id, week, 6, 6).await.unwrap();
    drop(ana);
    let mut ana = Client::resume(&url, &token).await;
    ana.send(ClientMsg::AdvancedStats { rules: Rules::Brazilian }).await;
    let ServerMsg::AdvancedStats { stats } =
        ana.expect("stats", |m| matches!(m, ServerMsg::AdvancedStats { .. })).await
    else {
        unreachable!()
    };
    assert!(stats.vip);
    assert_eq!(stats.games, 3);
    assert_eq!(stats.analysis.as_deref(), Some(&a), "the whole analysis, for VIP");
    assert_eq!(stats.mine.pockets[0], Tally { attempts: 10, made: 7 });
    assert_eq!(stats.mine.cuts[0], Tally { attempts: 10, made: 7 });
    let weeks: Vec<(i64, u32)> = stats.weeks.iter().map(|w| (w.week, w.pots.made)).collect();
    assert_eq!(weeks, [(week - 1, 1), (week, 6)], "oldest first");
    // No rated game yet: no league of their own (the league shown is the
    // one they start in, which has nobody with rated games).
    assert_eq!(stats.tier, None);
    assert_eq!(stats.league_players, 0);
}

/// Who may style their chat lines: VIPs and the staff (moderators too);
/// everyone else's read as written.
#[tokio::test]
async fn chat_lines_say_who_may_style_them() {
    use snook_legend_proto::chat_style::Styles;
    let (url, server) = start().await;
    let (mut ana, ana_token) = Client::register(&url, "ana").await;
    let (mut bob, bob_token) = Client::register(&url, "bob").await;
    let said = |text: &'static str| move |m: &ServerMsg| matches!(m, ServerMsg::Chat { line } if line.text == text);
    let styles = |m: ServerMsg| match m {
        ServerMsg::Chat { line } => line.styles,
        _ => unreachable!(),
    };
    ana.send(ClientMsg::Chat { text: "**plain**".into() }).await;
    assert_eq!(styles(bob.expect("plain", said("**plain**")).await), Styles::None);
    // A VIP.
    let ana_id = server.store.user_by_name("ana").await.unwrap().unwrap().id;
    server.store.set_vip(ana_id, snook_legend_server::now() + 3600, true).await.unwrap();
    drop(ana);
    let mut ana = Client::resume(&url, &ana_token).await;
    ana.send(ClientMsg::Chat { text: "**vip**".into() }).await;
    assert_eq!(styles(bob.expect("vip", said("**vip**")).await), Styles::Vip);
    // A moderator.
    let bob_id = server.store.user_by_name("bob").await.unwrap().unwrap().id;
    server.store.set_role(bob_id, snook_legend_proto::Role::Moderator).await.unwrap();
    drop(bob);
    let mut bob = Client::resume(&url, &bob_token).await;
    bob.send(ClientMsg::Chat { text: "[red]rules[/]".into() }).await;
    assert_eq!(styles(ana.expect("staff", said("[red]rules[/]")).await), Styles::Staff);
}

/// A poll in the lounge chat: votes counted by account, changed or taken
/// back, the counts sent to everyone, each player's own vote kept for
/// them; closed by its author (no one else), and no more votes then.
#[tokio::test]
async fn lounge_polls_count_votes() {
    let (url, _server) = start().await;
    let (mut ana, _) = Client::register(&url, "ana").await;
    let (mut bob, bob_token) = Client::register(&url, "bob").await;
    // Too few options.
    ana.send(ClientMsg::CreatePoll { question: "Hm?".into(), options: vec!["only".into()] }).await;
    ana.expect(
        "refused",
        |m| matches!(m, ServerMsg::Error { message } if message.contains("2 to 6")),
    )
    .await;
    let options = vec!["Brazilian".into(), "Official".into(), " brazilian ".into(), "".into()];
    ana.send(ClientMsg::CreatePoll { question: "Which rules?".into(), options }).await;
    let ServerMsg::Chat { line } =
        bob.expect("poll", |m| matches!(m, ServerMsg::Chat { line } if line.poll.is_some())).await
    else {
        unreachable!()
    };
    let poll = line.poll.clone().unwrap();
    assert_eq!(line.text, "Which rules?");
    assert_eq!(poll.options, ["Brazilian", "Official"], "each once, none empty");
    assert_eq!(poll.votes, [0, 0]);
    let id = line.id;
    // The counts as they come to everyone (each player's own votes too).
    let counts = |want: [u32; 2], closed: bool| move |m: &ServerMsg| matches!(m, ServerMsg::PollVotes { votes, closed: c, .. } if votes[..] == want && *c == closed);
    let is_votes = |m: &ServerMsg| matches!(m, ServerMsg::PollVotes { .. });
    bob.send(ClientMsg::VotePoll { id, option: Some(0) }).await;
    assert_eq!(
        bob.expect("voted", |m| matches!(m, ServerMsg::PollVoted { .. })).await,
        ServerMsg::PollVoted { id, option: Some(0) }
    );
    ana.expect("counts", counts([1, 0], false)).await;
    ana.send(ClientMsg::VotePoll { id, option: Some(1) }).await;
    bob.expect("counts", counts([1, 1], false)).await;
    // Bob changes his mind, then takes it back; a vote out of range is nothing.
    bob.send(ClientMsg::VotePoll { id, option: Some(1) }).await;
    ana.expect("counts", counts([0, 2], false)).await;
    bob.send(ClientMsg::VotePoll { id, option: Some(9) }).await;
    bob.send(ClientMsg::VotePoll { id, option: None }).await;
    ana.expect("counts", counts([0, 1], false)).await;
    // Bob's vote again, and he comes back: the poll and his vote are there.
    bob.send(ClientMsg::VotePoll { id, option: Some(0) }).await;
    ana.expect("counts", counts([1, 1], false)).await;
    drop(bob);
    let mut bob = Client::resume(&url, &bob_token).await;
    let ServerMsg::ChatHistory { lines, my_votes } =
        bob.expect("history", |m| matches!(m, ServerMsg::ChatHistory { .. })).await
    else {
        unreachable!()
    };
    let kept = lines.iter().find(|l| l.id == id).and_then(|l| l.poll.clone()).unwrap();
    assert_eq!(kept.votes, [1, 1]);
    assert_eq!(my_votes, [(id, 0)]);
    // Only its author closes it; then no more votes.
    bob.send(ClientMsg::ClosePoll { id }).await;
    ana.send(ClientMsg::ClosePoll { id }).await;
    bob.expect("closed", counts([1, 1], true)).await;
    bob.send(ClientMsg::VotePoll { id, option: Some(1) }).await;
    ana.send(ClientMsg::Chat { text: "after".into() }).await;
    let m = bob
        .expect("next", |m| {
            is_votes(m) || matches!(m, ServerMsg::Chat { line } if line.text == "after")
        })
        .await;
    assert!(matches!(m, ServerMsg::Chat { .. }), "no vote counted once closed");
    // One poll every few minutes.
    let options = vec!["Yes".into(), "No".into()];
    ana.send(ClientMsg::CreatePoll { question: "Again?".into(), options }).await;
    ana.expect(
        "too soon",
        |m| matches!(m, ServerMsg::Error { message } if message.contains("another poll")),
    )
    .await;
}

/// The leagues (0.14.4): a player's is the one of the highest rating they
/// had, kept when the rating falls. Each brings its achievement (which
/// carries the league's item) and its coins once; the tiers paid before
/// 0.14.4 are not paid again; the provisional games stop at Amateur II; and
/// signing in settles what an account reached before.
#[tokio::test]
async fn leagues_are_kept_and_pay_once() {
    use snook_legend_core::GameOverReason;
    use snook_legend_proto::{Climb, Tier};
    use snook_legend_server::account::league_rewards;
    use snook_legend_server::store::MatchRecord;
    let (url, server) = start().await;
    let (ana, ana_token) = Client::register(&url, "ana").await;
    let (bob, bob_token) = Client::register(&url, "bob").await;
    let (carl, carl_token) = Client::register(&url, "carl").await;
    drop((ana, bob, carl));
    let store = &server.store;
    let user = |name: &'static str| async move { store.user_by_name(name).await.unwrap().unwrap() };
    let (a, b, c) = (user("ana").await.id, user("bob").await.id, user("carl").await.id);
    let game = |players: [i64; 2], delta: [i32; 2], after: [i32; 2], at: i64| MatchRecord {
        players,
        winner: 0,
        reason: GameOverReason::PocketedEight,
        rated: true,
        rules: Rules::Brazilian,
        delta,
        ratings_after: after,
        shots: 30,
        tournament: None,
        eight_win: true,
        runout: false,
        shutout: false,
        break_win: false,
        ended_at: at,
        replay: None,
        stats: Default::default(),
        abandoned: None,
        room: None,
        counts: true,
    };
    let leagues = |id: i64| async move {
        let mut codes: Vec<String> = store
            .achievements(id)
            .await
            .unwrap()
            .into_iter()
            .map(|(code, _)| code)
            .filter(|code| code.starts_with("league_"))
            .collect();
        codes.sort();
        codes
    };
    let paid = |id: i64| async move {
        let mut rows: Vec<(String, i64)> = store
            .ledger(id, 200)
            .await
            .unwrap()
            .into_iter()
            .filter(|r| r.reason == "league")
            .map(|r| (r.reference.unwrap_or_default(), r.delta))
            .collect();
        rows.sort();
        rows
    };
    // Ten rated games: Ana at 1248, two points from Amateur I, a Rookie.
    store.record_match(&game([a, b], [48, -48], [1248, 1152], 1000)).await.unwrap();
    for n in 1..10 {
        store.record_match(&game([a, b], [0, 0], [1248, 1152], 1000 + n)).await.unwrap();
    }
    let mut ana = Client::resume(&url, &ana_token).await;
    let mut bob = Client::resume(&url, &bob_token).await;
    assert!(leagues(a).await.is_empty() && paid(a).await.is_empty());
    // She wins a rated game: Amateur I. The result says where the game
    // left each of them, and the league brings its achievement and coins.
    play(&mut ana, &mut bob, "bob", "ana", true).await;
    bob.send(ClientMsg::Resign).await;
    let ServerMsg::MatchEnded { result } =
        ana.expect("over", |m| matches!(m, ServerMsg::MatchEnded { .. })).await
    else {
        unreachable!()
    };
    let (w, l) = (result.winner, 1 - result.winner);
    let rating = result.new_ratings[w];
    assert!((1250..1262).contains(&rating), "{rating}");
    let climb = result.climb.expect("a rated game");
    assert_eq!(climb[w], Climb { peak_before: 1248, peak: rating, games: 11 });
    assert_eq!(climb[w].reached().collect::<Vec<_>>(), [Tier::Amateur1]);
    // (Bob never went above where he started.)
    assert_eq!(climb[l], Climb { peak_before: 1200, peak: 1200, games: 11 });
    assert_eq!(climb[l].reached().count(), 0);
    let (before, coins) = ana
        .until(
            "league coins",
            |m| matches!(m, ServerMsg::CoinsEarned { reason, .. } if reason == "league"),
        )
        .await;
    assert!(matches!(coins, ServerMsg::CoinsEarned { amount: 50, .. }), "{coins:?}");
    assert!(before.iter().any(
        |m| matches!(m, ServerMsg::AchievementUnlocked { code } if code == "league_amateur_1")
    ));
    assert_eq!(leagues(a).await, ["league_amateur_1"]);
    assert_eq!(paid(a).await, [(format!("league:{a}:Amateur"), 50)]);
    // Her profile: the peak her league comes from, and how many players
    // each league has.
    ana.send(ClientMsg::LeaveMatch).await;
    bob.send(ClientMsg::LeaveMatch).await;
    ana.send(ClientMsg::Profile { username: "ana".into() }).await;
    let ServerMsg::Profile { profile } =
        ana.expect("profile", |m| matches!(m, ServerMsg::Profile { .. })).await
    else {
        unreachable!()
    };
    let standing = profile.player.standings.get(Rules::Brazilian);
    assert_eq!((standing.rating, standing.peak, standing.games), (rating, rating, 11));
    assert_eq!(profile.player.tier_in(Rules::Brazilian), Tier::Amateur1);
    let mut players = vec![0; Tier::ALL.len()];
    (players[Tier::Rookie.index()], players[Tier::Amateur1.index()]) = (1, 1);
    assert_eq!(*profile.league_players.get(Rules::Brazilian), players);
    assert_eq!(profile.league_players.get(Rules::Official).iter().sum::<u32>(), 0);
    drop((ana, bob));
    // Her rating falls: the league stays, and nothing is paid again when
    // she comes back up.
    store.record_match(&game([b, a], [0, -80], [1152, rating - 80], 2000)).await.unwrap();
    store.record_match(&game([a, b], [90, 0], [rating + 10, 1152], 2001)).await.unwrap();
    let fresh = user("ana").await;
    assert_eq!(fresh.records.get(Rules::Brazilian).tier(), Tier::Amateur1);
    league_rewards(&server, &fresh).await;
    assert_eq!(leagues(a).await, ["league_amateur_1"]);
    assert_eq!(paid(a).await.len(), 1);
    // Bob was paid for the Skilled tier before 0.14.4 (1300, now inside
    // Amateur I): Amateur II, which took its place, pays him nothing more.
    assert!(
        store.credit(b, 100, "league", Some(&format!("league:{b}:Skilled")), 900).await.unwrap()
    );
    store.record_match(&game([b, a], [270, 0], [1422, rating + 10], 2002)).await.unwrap();
    league_rewards(&server, &user("bob").await).await;
    assert_eq!(leagues(b).await, ["league_amateur_1", "league_amateur_2"]);
    assert_eq!(
        paid(b).await,
        [(format!("league:{b}:Amateur"), 50), (format!("league:{b}:Skilled"), 100)]
    );
    // Carl is far up after three games: provisional, no higher than
    // Amateur II.
    store.record_match(&game([c, a], [420, 0], [1620, rating + 10], 3000)).await.unwrap();
    for n in 1..3 {
        store.record_match(&game([c, a], [0, 0], [1620, rating + 10], 3000 + n)).await.unwrap();
    }
    let fresh = user("carl").await;
    assert_eq!(fresh.records.get(Rules::Brazilian).tier(), Tier::PROVISIONAL_CAP);
    league_rewards(&server, &fresh).await;
    assert_eq!(leagues(c).await, ["league_amateur_1", "league_amateur_2"]);
    // His tenth game lets the peak count, and signing in settles it.
    for n in 3..10 {
        store.record_match(&game([c, a], [0, 0], [1620, rating + 10], 3000 + n)).await.unwrap();
    }
    let mut carl = Client::connect(&url).await;
    carl.send(ClientMsg::Resume { token: carl_token }).await;
    let (_, coins) = carl
        .until(
            "league coins",
            |m| matches!(m, ServerMsg::CoinsEarned { reason, .. } if reason == "league"),
        )
        .await;
    assert!(matches!(coins, ServerMsg::CoinsEarned { amount: 200, .. }), "{coins:?}");
    assert_eq!(leagues(c).await, ["league_amateur_1", "league_amateur_2", "league_skilled_1"]);
    assert_eq!(
        paid(c).await,
        [
            (format!("league:{c}:Amateur"), 50),
            (format!("league:{c}:Expert"), 200),
            (format!("league:{c}:Skilled"), 100)
        ]
    );
    // What a game of 0.14.3 reads of a league it doesn't know: one of its
    // seven tiers.
    carl.send(ClientMsg::AdvancedStats { rules: Rules::Brazilian }).await;
    let ServerMsg::AdvancedStats { stats } =
        carl.expect("stats", |m| matches!(m, ServerMsg::AdvancedStats { .. })).await
    else {
        unreachable!()
    };
    assert_eq!(stats.reached, Some(Tier::Skilled1));
    assert_eq!(stats.tier.map(|t| t.legacy_code()), Some("skilled"));
}
