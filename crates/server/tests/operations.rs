//! Operations and the economy end to end (0.12): settings changed live
//! from the portal, sales in the shop, auctions, the daily bonus's streak,
//! paid username changes, maintenance announced, the supporters' credits,
//! official tournaments kept, the analytics and the public API.

mod common;

use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use snook_legend_proto::ops::AuctionState;
use snook_legend_proto::{ClientMsg, PROTOCOL_VERSION, Role, Rules, ServerMsg, parse_server};
use snook_legend_server::lounge::Settings;
use snook_legend_server::store::{
    BidOutcome, Export, NewAuction, NewPromotion, NewUser, OfficialRecord, Store,
};
use snook_legend_server::{Config, Server, now, serve};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

const PASSWORD: &str = "correct-horse-1";

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Running {
    url: String,
    host: String,
    server: Arc<Server>,
}

async fn user(server: &Server, name: &str, role: Role) -> i64 {
    let hash = server.hash_password(PASSWORD).await.unwrap();
    let new = NewUser {
        username: name,
        password_hash: &hash,
        country: "BR",
        rating: 1200,
        role,
        ip: "1.2.3.4",
        minor: Some(false),
    };
    server.store.create_user(&new).await.unwrap().expect("a new account").id
}

/// A server with an administrator ("boss") and a moderator ("mod").
async fn start() -> Running {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let settings = Settings { max_connections_per_ip: 100, ..Settings::default() };
    let config = Config { bind: addr, settings, admins: vec!["boss".into()], ..Config::default() };
    let server = Server::with_store(config, Store::memory()).await;
    user(&server, "boss", Role::Player).await;
    user(&server, "mod", Role::Moderator).await;
    tokio::spawn(serve(listener, server.clone()));
    Running { url: format!("ws://{addr}/ws"), host: addr.to_string(), server }
}

struct Client {
    ws: Ws,
}

impl Client {
    async fn send(&mut self, msg: ClientMsg) {
        self.ws.send(Message::Text(msg.to_json().into())).await.unwrap();
    }

    async fn expect<F: Fn(&ServerMsg) -> bool>(&mut self, what: &str, pred: F) -> ServerMsg {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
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
                    return m;
                }
            }
        }
    }

    async fn login(url: &str, name: &str) -> Client {
        let (ws, _) = connect_async(url).await.unwrap();
        let mut c = Client { ws };
        c.send(ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            rules: Rules::Brazilian,
            client: Default::default(),
        })
        .await;
        c.send(ClientMsg::Login { username: name.into(), password: PASSWORD.into() }).await;
        c.expect("auth", |m| matches!(m, ServerMsg::AuthOk { .. })).await;
        c
    }

    async fn error(&mut self) -> String {
        match self.expect("an error", |m| matches!(m, ServerMsg::Error { .. })).await {
            ServerMsg::Error { message } => message,
            _ => unreachable!(),
        }
    }
}

/// A small HTTP client over a raw socket: (status, headers, body).
async fn raw(
    host: &str,
    method: &str,
    path: &str,
    token: &str,
    body: &str,
) -> (u16, String, String) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = TcpStream::connect(host).await.unwrap();
    let auth =
        if token.is_empty() { String::new() } else { format!("Authorization: Bearer {token}\r\n") };
    let req = format!(
        "{method} {path} HTTP/1.0\r\nHost: {host}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).await.unwrap();
    let out = String::from_utf8_lossy(&out).to_string();
    let code = out[9..12].parse().unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap_or((&out, ""));
    (code, head.to_string(), body.to_string())
}

async fn request(host: &str, method: &str, path: &str, token: &str, body: &str) -> (u16, Value) {
    let (code, _, body) = raw(host, method, path, token, body).await;
    (code, serde_json::from_str(&body).unwrap_or(Value::Null))
}

async fn token(host: &str, name: &str) -> String {
    common::staff_token(host, name, PASSWORD).await
}

#[tokio::test]
async fn settings_change_live_and_are_audited() {
    let s = start().await;
    let boss = token(&s.host, "boss").await;
    let moderator = token(&s.host, "mod").await;
    let (code, v) = request(&s.host, "GET", "/admin/api/settings", &moderator, "").await;
    assert_eq!(code, 200, "moderators read them: {v}");
    let clock = v["settings"].as_array().unwrap().iter().find(|x| x["key"] == "shot_clock_secs");
    let clock = clock.expect("the shot clock is a setting");
    assert_eq!((clock["value"].clone(), clock["source"].clone()), (json!(30), json!("default")));
    let body = r#"{"value": 45}"#;
    let (code, _) =
        request(&s.host, "POST", "/admin/api/settings/shot_clock_secs", &moderator, body).await;
    assert_eq!(code, 403, "only administrators change them");
    let (code, v) =
        request(&s.host, "POST", "/admin/api/settings/shot_clock_secs", &boss, body).await;
    assert_eq!((code, v["value"].clone()), (200, json!(45)), "{v}");
    assert_eq!(s.server.with(|l| l.settings.shot_clock), Duration::from_secs(45), "at once");
    let (code, v) =
        request(&s.host, "POST", "/admin/api/settings/shot_clock_secs", &boss, r#"{"value": 5}"#)
            .await;
    assert_eq!(code, 400, "out of range: {v}");
    let (code, _) =
        request(&s.host, "POST", "/admin/api/settings/nothing", &boss, r#"{"value": 1}"#).await;
    assert_eq!(code, 400);
    // The weekly cup from the portal.
    for (k, v) in [("cup_enabled", "true"), ("cup_format", "\"knockout\""), ("cup_size", "32")] {
        let (code, r) = request(
            &s.host,
            "POST",
            &format!("/admin/api/settings/{k}"),
            &boss,
            &format!(r#"{{"value": {v}}}"#),
        )
        .await;
        assert_eq!(code, 200, "{k}: {r}");
    }
    let cup = s.server.with(|l| l.settings.cup.clone()).expect("the cup is on");
    assert_eq!((cup.format, cup.size), (snook_legend_proto::TournamentFormat::Knockout, 32));
    let (code, v) =
        request(&s.host, "POST", "/admin/api/settings/shot_clock_secs/reset", &boss, "").await;
    assert_eq!((code, v["value"].clone()), (200, json!(30)));
    assert_eq!(s.server.with(|l| l.settings.shot_clock), Duration::from_secs(30));
    let audit = s.server.store.audit_log(20).await.unwrap();
    assert!(audit.iter().any(|a| a.action == "setting" && a.target == "shot_clock_secs"));
    assert!(audit.iter().any(|a| a.action == "setting-reset"));
    // A server started on the same store finds them in force.
    let config = Config { settings: Settings::default(), ..Config::default() };
    let again = Server::with_store(config, s.server.store.share().unwrap()).await;
    assert_eq!(again.with(|l| l.settings.cup.as_ref().map(|c| c.size)), Some(32));
}

#[tokio::test]
async fn a_sale_lowers_what_items_cost() {
    let s = start().await;
    let boss = token(&s.host, "boss").await;
    let ana = user(&s.server, "ana", Role::Player).await;
    let item = snook_legend_proto::shop::item("cloth_blue").unwrap();
    let price = item.coins().unwrap() as i64;
    s.server.store.credit(ana, price, "staff: test", None, now()).await.unwrap();
    let mut c = Client::login(&s.url, "ana").await;
    let body = json!({
        "title": "Weekend sale", "kind": "discount", "percent": 30,
        "categories": ["cloth"], "starts_at": now(), "ends_at": now() + 3600,
    });
    let (code, v) =
        request(&s.host, "POST", "/admin/api/promotions", &boss, &body.to_string()).await;
    assert_eq!(code, 200, "{v}");
    let msg = c
        .expect(
            "the promotions",
            |m| matches!(m, ServerMsg::Promotions { list } if !list.is_empty()),
        )
        .await;
    let ServerMsg::Promotions { list } = msg else { unreachable!() };
    assert_eq!((list[0].percent, list[0].title.as_str()), (30, "Weekend sale"));
    c.send(ClientMsg::BuyItem { code: item.code.into() }).await;
    c.expect("bought", |m| matches!(m, ServerMsg::ItemBought { .. })).await;
    let left = s.server.store.wallet(ana).await.unwrap().coins;
    // (With the daily bonus of signing in.)
    let paid = snook_legend_proto::ops::discounted(price as u32, 30) as i64;
    assert_eq!(left, price + 5 - paid);
    // Called off: players are told (the list is empty).
    let id = v["id"].as_i64().unwrap();
    let (code, _) =
        request(&s.host, "POST", &format!("/admin/api/promotions/{id}/cancel"), &boss, "").await;
    assert_eq!(code, 200);
    c.expect("none any more", |m| matches!(m, ServerMsg::Promotions { list } if list.is_empty()))
        .await;
    let bad = json!({"title": "x", "kind": "discount", "percent": 95, "codes": ["cloth_blue"],
                     "starts_at": now(), "ends_at": now() + 60});
    let (code, _) =
        request(&s.host, "POST", "/admin/api/promotions", &boss, &bad.to_string()).await;
    assert_eq!(code, 400, "at most 90% off");
}

#[tokio::test]
async fn auctions_hold_bids_and_give_them_back() {
    let store = Store::memory();
    let t = now();
    let mk = |name: &'static str| NewUser {
        username: name,
        password_hash: "x",
        country: "BR",
        rating: 1200,
        role: Role::Player,
        ip: "1.2.3.4",
        minor: Some(false),
    };
    let a = store.create_user(&mk("ana")).await.unwrap().unwrap().id;
    let b = store.create_user(&mk("bob")).await.unwrap().unwrap().id;
    store.credit(a, 1000, "staff: test", None, t).await.unwrap();
    store.credit(b, 1000, "staff: test", None, t).await.unwrap();
    let new = NewAuction {
        code: "cloth_blue",
        starts_at: t - 10,
        ends_at: t + 3600,
        min_bid: 100,
        min_increment: 50,
        by: a,
        at: t,
    };
    let id = store.add_auction(&new).await.unwrap();
    assert_eq!(store.bid(id, a, 50, t, 120, 120).await.unwrap(), BidOutcome::TooLow(100));
    let placed = store.bid(id, a, 100, t, 120, 120).await.unwrap();
    assert_eq!(placed, BidOutcome::Placed { outbid: None, ends_at: t + 3600 });
    assert_eq!(store.wallet(a).await.unwrap().coins, 900, "held");
    assert_eq!(store.bid(id, b, 120, t, 120, 120).await.unwrap(), BidOutcome::TooLow(150));
    assert_eq!(store.bid(id, b, 5000, t, 120, 120).await.unwrap(), BidOutcome::NotEnoughCoins);
    let placed = store.bid(id, b, 150, t, 120, 120).await.unwrap();
    assert_eq!(placed, BidOutcome::Placed { outbid: Some((a, 100)), ends_at: t + 3600 });
    assert_eq!(store.wallet(a).await.unwrap().coins, 1000, "back at once");
    assert_eq!(store.wallet(b).await.unwrap().coins, 850);
    // At the last moment: the end moves on.
    let late = t + 3550;
    let placed = store.bid(id, a, 300, late, 120, 120).await.unwrap();
    assert_eq!(placed, BidOutcome::Placed { outbid: Some((b, 150)), ends_at: late + 120 });
    assert_eq!(store.settle_auction(id, t + 3600).await.unwrap(), None, "not over yet");
    let (row, given) = store.settle_auction(id, late + 120).await.unwrap().expect("settled");
    assert!(given);
    assert_eq!((row.leader.as_str(), row.bid), ("ana", 300));
    assert!(store.wallet(a).await.unwrap().owned.iter().any(|o| o == "cloth_blue"));
    assert_eq!(store.wallet(a).await.unwrap().coins, 700, "the coins left the economy");
    assert_eq!(store.bid(id, b, 400, late + 200, 120, 120).await.unwrap(), BidOutcome::NotOpen);
    assert_eq!(store.cancel_auction(id, late + 300).await.unwrap(), None, "settled already");
    // Called off: the leader's coins come back.
    let id = store.add_auction(&NewAuction { code: "cloth_red", ..new }).await.unwrap();
    store.bid(id, b, 200, t, 120, 120).await.unwrap();
    assert_eq!(store.cancel_auction(id, t + 1).await.unwrap(), Some(Some((b, 200))));
    assert_eq!(store.wallet(b).await.unwrap().coins, 1000);
    assert_eq!(store.auction_bids(id, 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn players_bid_and_are_told_when_outbid() {
    let s = start().await;
    let boss = token(&s.host, "boss").await;
    let ana = user(&s.server, "ana", Role::Player).await;
    let bob = user(&s.server, "bob", Role::Player).await;
    for id in [ana, bob] {
        s.server.store.credit(id, 1000, "staff: test", None, now()).await.unwrap();
    }
    let body = json!({"code": "cloth_blue", "starts_at": now(), "ends_at": now() + 3600,
                      "min_bid": 100, "min_increment": 10});
    let (code, v) = request(&s.host, "POST", "/admin/api/auctions", &boss, &body.to_string()).await;
    assert_eq!(code, 200, "{v}");
    let id = v["id"].as_i64().unwrap();
    let body = json!({"code": "cloth_green", "starts_at": now(), "ends_at": now() + 3600,
                      "min_bid": 1});
    let (code, _) = request(&s.host, "POST", "/admin/api/auctions", &boss, &body.to_string()).await;
    assert_eq!(code, 400, "a free item isn't auctioned");
    let mut a = Client::login(&s.url, "ana").await;
    let mut b = Client::login(&s.url, "bob").await;
    a.send(ClientMsg::Auctions).await;
    let msg = a.expect("the auctions", |m| matches!(m, ServerMsg::Auctions { .. })).await;
    let ServerMsg::Auctions { list } = msg else { unreachable!() };
    assert_eq!((list.len(), list[0].state), (1, AuctionState::Open));
    a.send(ClientMsg::Bid { id, amount: 50 }).await;
    assert_eq!(a.error().await, "Bid at least 100 coins.");
    a.send(ClientMsg::Bid { id, amount: 100 }).await;
    b.expect(
        "ana leads",
        |m| matches!(m, ServerMsg::AuctionUpdated { auction } if auction.leader == "ana"),
    )
    .await;
    b.send(ClientMsg::Bid { id, amount: 110 }).await;
    a.expect("bob leads", |m| {
        matches!(m, ServerMsg::AuctionUpdated { auction } if auction.leader == "bob" && auction.bid == 110)
    })
    .await;
    // (With the daily bonus of signing in.)
    assert_eq!(s.server.store.wallet(ana).await.unwrap().coins, 1005, "ana's coins back");
    assert_eq!(s.server.store.wallet(bob).await.unwrap().coins, 895);
    // Leading an auction, an account can't be deleted.
    b.send(ClientMsg::DeleteAccount { password: PASSWORD.into() }).await;
    assert!(b.error().await.contains("highest bid"));
    // Called off from the portal: bob's coins come back too.
    let (code, v) =
        request(&s.host, "POST", &format!("/admin/api/auctions/{id}/cancel"), &boss, "").await;
    assert_eq!((code, v["refunded"].clone()), (200, json!(110)));
    assert_eq!(s.server.store.wallet(bob).await.unwrap().coins, 1005);
}

#[tokio::test]
async fn the_daily_bonus_grows_with_a_streak() {
    let store = Store::memory();
    let id = store
        .create_user(&NewUser {
            username: "ana",
            password_hash: "x",
            country: "BR",
            rating: 1200,
            role: Role::Player,
            ip: "1.2.3.4",
            minor: Some(false),
        })
        .await
        .unwrap()
        .unwrap()
        .id;
    let day = 20_000;
    let claim = |d: i64| {
        let store = &store;
        async move { store.claim_daily_streak(id, d, 5, 5, 3).await.unwrap() }
    };
    assert_eq!(claim(day).await.map(|c| (c.day, c.coins)), Some((1, 5)));
    assert_eq!(claim(day).await, None, "once a day");
    assert_eq!(claim(day + 1).await.map(|c| (c.day, c.coins)), Some((2, 10)));
    assert_eq!(claim(day + 2).await.map(|c| (c.day, c.coins)), Some((3, 15)));
    assert_eq!(claim(day + 3).await.map(|c| (c.day, c.coins)), Some((4, 15)), "the top stays");
    assert_eq!(claim(day + 5).await.map(|c| (c.day, c.coins)), Some((1, 5)), "a day missed");
    assert_eq!(store.wallet(id).await.unwrap().coins, 50);
}

#[tokio::test]
async fn signing_in_brings_the_streak_and_a_paid_rename_costs_coins() {
    let s = start().await;
    let ana = user(&s.server, "ana", Role::Player).await;
    let mut c = Client::login(&s.url, "ana").await;
    let msg = c.expect("the streak", |m| matches!(m, ServerMsg::DailyStreak { .. })).await;
    assert!(matches!(msg, ServerMsg::DailyStreak { day: 1, coins: 5, tomorrow: 10 }), "{msg:?}");
    // The free changes used: one more costs coins.
    let mut fresh = s.server.store.user_by_id(ana).await.unwrap().unwrap();
    for n in 0..snook_legend_proto::MAX_NAME_CHANGES {
        let name = format!("ana{n}");
        s.server
            .store
            .change_username(ana, &name, snook_legend_proto::MAX_NAME_CHANGES)
            .await
            .unwrap();
        fresh.username = name;
    }
    drop(c);
    let mut c = Client::login(&s.url, &fresh.username).await;
    c.send(ClientMsg::Account).await;
    let msg = c.expect("the account", |m| matches!(m, ServerMsg::Account { .. })).await;
    let ServerMsg::Account { name_changes_left, name_change_price, .. } = msg else {
        unreachable!()
    };
    assert_eq!((name_changes_left, name_change_price), (0, 1500));
    c.send(ClientMsg::ChangeUsername { username: "anna".into() }).await;
    assert_eq!(c.error().await, "Not enough coins.");
    s.server.store.credit(ana, 2000, "staff: test", None, now()).await.unwrap();
    c.send(ClientMsg::ChangeUsername { username: "anna".into() }).await;
    c.expect("renamed", |m| matches!(m, ServerMsg::Notice { text } if text == "Username changed."))
        .await;
    let coins = s.server.store.wallet(ana).await.unwrap().coins;
    assert_eq!(coins, 5 + 2000 - 1500);
}

#[tokio::test]
async fn maintenance_is_announced_and_starts_once() {
    let s = start().await;
    let boss = token(&s.host, "boss").await;
    let _ana = user(&s.server, "ana", Role::Player).await;
    let mut c = Client::login(&s.url, "ana").await;
    let at = now() + 1800;
    let body = json!({"at": at, "minutes": 20, "message": "New tables"});
    let (code, v) =
        request(&s.host, "POST", "/admin/api/maintenance", &boss, &body.to_string()).await;
    assert_eq!(code, 200, "{v}");
    let msg = c
        .expect("the banner", |m| matches!(m, ServerMsg::Maintenance { at: a, .. } if *a == at))
        .await;
    assert!(matches!(msg, ServerMsg::Maintenance { minutes: 20, .. }));
    let (code, _) =
        request(&s.host, "POST", "/admin/api/maintenance", &boss, &body.to_string()).await;
    assert_eq!(code, 400, "one at a time");
    let id = v["id"].as_i64().unwrap();
    let (code, _) =
        request(&s.host, "POST", &format!("/admin/api/maintenance/{id}/cancel"), &boss, "").await;
    assert_eq!(code, 200);
    c.expect("called off", |m| matches!(m, ServerMsg::Maintenance { at: 0, .. })).await;
    // Only one server goes down for a window.
    let store = &s.server.store;
    let id = store.add_maintenance(now() - 1, 10, "", 1, now()).await.unwrap();
    assert!(store.start_maintenance(id, now()).await.unwrap());
    assert!(!store.start_maintenance(id, now()).await.unwrap());
    assert!(!store.cancel_maintenance(id, now()).await.unwrap(), "started already");
    // A stop that began before this server started is over; one that began
    // since is under way.
    let old = store.add_maintenance(now() - 86_400, 10, "", 1, now() - 90_000).await.unwrap();
    assert!(store.start_maintenance(old, now() - 86_400).await.unwrap());
    let (_, v) = request(&s.host, "GET", "/admin/api/maintenance", &boss, "").await;
    let status = |id: i64| {
        v["maintenance"].as_array().unwrap().iter().find(|m| m["id"] == id).unwrap()["status"]
            .clone()
    };
    assert_eq!(status(old), "done", "{v}");
    assert_eq!(status(id), "started", "{v}");
}

#[tokio::test]
async fn supporters_choose_to_be_in_the_credits() {
    let s = start().await;
    let ana = user(&s.server, "ana", Role::Player).await;
    let _bob = user(&s.server, "bob", Role::Player).await;
    let mut b = Client::login(&s.url, "bob").await;
    b.send(ClientMsg::SetCredits { show: true }).await;
    assert_eq!(b.error().await, "The credits are for VIP members, now or before.");
    s.server.store.set_vip(ana, now() + 86_400, true).await.unwrap();
    let mut a = Client::login(&s.url, "ana").await;
    a.send(ClientMsg::SetCredits { show: true }).await;
    let msg = a.expect("the account", |m| matches!(m, ServerMsg::Account { .. })).await;
    assert!(matches!(msg, ServerMsg::Account { supporter: true, in_credits: true, .. }));
    a.send(ClientMsg::Supporters).await;
    let msg = a.expect("the credits", |m| matches!(m, ServerMsg::Supporters { .. })).await;
    let ServerMsg::Supporters { list } = msg else { unreachable!() };
    assert_eq!(
        list.iter().map(|x| (x.username.as_str(), x.vip)).collect::<Vec<_>>(),
        [("ana", true)]
    );
    let (code, v) = request(&s.host, "GET", "/api/supporters", "", "").await;
    assert_eq!((code, v[0]["username"].clone()), (200, json!("ana")));
    let (code, v) = request(&s.host, "GET", "/api/players/ANA", "", "").await;
    assert_eq!((code, v["supporter"].clone(), v["vip"].clone()), (200, json!(true), json!(true)));
}

#[tokio::test]
async fn the_public_api_shows_players_and_official_tournaments() {
    let s = start().await;
    let ana = user(&s.server, "ana", Role::Player).await;
    let bob = user(&s.server, "bob", Role::Player).await;
    let (code, head, body) = raw(&s.host, "GET", "/api/players/ana", "", "").await;
    assert_eq!(code, 200, "{body}");
    assert!(head.to_lowercase().contains("access-control-allow-origin: *"));
    assert!(head.to_lowercase().contains("max-age=60"));
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["username"], "ana");
    assert_eq!(v["ratings"][0]["rules"], "brazilian");
    assert_eq!(v["ratings"][0]["rank"], Value::Null, "no rated game");
    assert_eq!(v["ratings"][0]["tier"], "rookie");
    assert_eq!(v["ratings"][0]["provisional"], true);
    assert_eq!(v["role"], "player");
    for path in ["/api/players/nobody", "/api/players/a%20b", "/api/tournaments/99"] {
        let (code, _) = request(&s.host, "GET", path, "", "").await;
        assert_eq!(code, 404, "{path}");
    }
    // A banned player is not shown.
    s.server.store.set_ban(bob, Some(now() + 3600), Some("cheating")).await.unwrap();
    let (code, _) = request(&s.host, "GET", "/api/players/bob", "", "").await;
    assert_eq!(code, 404);
    let detail = json!({
        "players": [{"id": ana, "username": "ana", "country": "BR", "seed": 1},
                    {"id": bob, "username": "bob", "country": "BR", "seed": 2}],
        "rounds": [[{"a": ana, "b": bob, "winner": ana}]],
        "standings": [],
    });
    let record = OfficialRecord {
        key: "7:100".into(),
        event_id: Some(3),
        name: "Winter Cup".into(),
        rules: Rules::Official,
        format: "knockout".into(),
        size: 4,
        players: 2,
        rated: true,
        entry_fee: 100,
        prize_pool: 180,
        prizes: vec![140, 40],
        item_prize: String::new(),
        champion_id: Some(ana),
        runner_up_id: Some(bob),
        detail: detail.to_string(),
        starts_at: 100,
        ends_at: 200,
    };
    let id = s.server.store.record_official(&record).await.unwrap().expect("kept");
    assert_eq!(s.server.store.record_official(&record).await.unwrap(), None, "once");
    let (code, v) = request(&s.host, "GET", "/api/tournaments?limit=5", "", "").await;
    assert_eq!(code, 200);
    assert_eq!((v[0]["id"].clone(), v[0]["champion"].clone()), (json!(id), json!("ana")));
    assert_eq!(v[0]["prize_pool"], 180);
    // Renamed since: the bracket shows the name now.
    s.server.store.change_username(ana, "anna", 3).await.unwrap();
    let (code, v) = request(&s.host, "GET", &format!("/api/tournaments/{id}"), "", "").await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["rounds"][0][0]["a"], "anna");
    assert_eq!(v["rounds"][0][0]["winner"], "anna");
    assert_eq!(v["players"][1]["seed"], 2);
    assert_eq!(v["prizes"], json!([140, 40]));
    assert_eq!(v["champion"], "anna");
    let (code, _) = request(&s.host, "GET", "/api/players/ana", "", "").await;
    assert_eq!(code, 404, "a name left behind");
}

#[tokio::test]
async fn a_connection_that_never_finishes_its_request_is_closed() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let header_timeout = Duration::from_secs(2);
    let config = Config { header_timeout, ..Config::default() };
    let server = Server::with_store(config, Store::memory()).await;
    user(&server, "ana", Role::Player).await;
    tokio::spawn(serve(listener, server));
    // A game's connection (a WebSocket) outlives it: the timeout is only
    // for a request's headers.
    let mut ana = Client::login(&format!("ws://{host}/ws"), "ana").await;
    for _ in 0..3 {
        tokio::time::sleep(header_timeout).await;
        ana.send(ClientMsg::Ping).await;
        ana.expect("the answer", |m| matches!(m, ServerMsg::Pong)).await;
    }
    // Half a request, then nothing (a "slowloris"): closed, not kept for ever.
    let mut c = TcpStream::connect(&host).await.unwrap();
    c.write_all(b"GET /health HTTP/1.1\r\nHost: x\r\n").await.unwrap();
    let mut buf = [0u8; 64];
    let read = tokio::time::timeout(Duration::from_secs(20), c.read(&mut buf)).await;
    assert!(matches!(read, Ok(Ok(0)) | Ok(Err(_))), "still open: {read:?}");
    // Requests sent in one go are answered as before.
    let (code, _, body) = raw(&host, "GET", "/health", "", "").await;
    assert_eq!((code, body.as_str()), (200, "ok"));
}

#[tokio::test]
async fn the_public_api_slows_down_an_address_that_asks_too_often() {
    let s = start().await;
    user(&s.server, "ana", Role::Player).await;
    // Each page is a dozen database requests: one address gets a burst,
    // then a few a second.
    let mut refused = None;
    for i in 0..80 {
        let (code, head, _) = raw(&s.host, "GET", "/api/players/ana", "", "").await;
        if code == 429 {
            refused = Some((i, head.to_lowercase()));
            break;
        }
        assert_eq!(code, 200);
    }
    let (i, head) = refused.expect("turned away at some point");
    assert!(i >= 30, "not before the burst: {i}");
    assert!(head.contains("retry-after: 1") && head.contains("access-control-allow-origin: *"));
    // The game's own ranking (kept a few seconds) is not counted.
    let (code, _) = request(&s.host, "GET", "/api/leaderboard", "", "").await;
    assert_eq!(code, 200);
}

#[tokio::test]
async fn the_analytics_and_exports_read_the_economy() {
    let s = start().await;
    let boss = token(&s.host, "boss").await;
    let moderator = token(&s.host, "mod").await;
    let ana = user(&s.server, "ana", Role::Player).await;
    s.server.store.credit(ana, 1000, "staff: test", None, now()).await.unwrap();
    s.server.store.buy_item(ana, "cloth_blue", 500, now()).await.unwrap();
    let (code, v) =
        request(&s.host, "GET", "/admin/api/analytics/coins?days=7", &moderator, "").await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["days"].as_array().unwrap().len(), 7);
    assert_eq!(v["totals"]["created"]["staff"], 1000);
    assert_eq!(v["totals"]["spent"]["shop:cloth"], 500);
    assert_eq!(v["supply"], 500);
    let (code, v) = request(&s.host, "GET", "/admin/api/analytics/sellers", &moderator, "").await;
    assert_eq!(code, 200);
    assert_eq!(v["items"][0]["code"], "cloth_blue");
    assert_eq!(v["items"][0]["days_7"]["sales"], 1);
    assert!(v["never_sold"].as_array().unwrap().iter().all(|i| i["code"] != "cloth_blue"));
    let (code, v) = request(&s.host, "GET", "/admin/api/analytics/countries", &moderator, "").await;
    assert_eq!((code, v["countries"][0]["country"].clone()), (200, json!("BR")));
    // By the profile's country: seen lately, and what their games run on
    // (not known: none of these signed in from a game).
    let br = &v["countries"][0];
    assert_eq!(br["players"], 3, "{v}");
    assert_eq!((br["active_7d"].clone(), br["active_30d"].clone()), (json!(3), json!(3)), "{v}");
    assert_eq!(br["platforms"], json!({ "unknown": 3 }), "{v}");
    let (code, v) =
        request(&s.host, "GET", "/admin/api/analytics/hours?weeks=2&tz=-180", &moderator, "").await;
    assert_eq!((code, v["cells"].as_array().map(|c| c.len())), (200, Some(7 * 24)));
    let (code, _) = request(&s.host, "GET", "/admin/api/analytics/vip", &moderator, "").await;
    assert_eq!(code, 403, "money is for administrators");
    let (code, v) = request(&s.host, "GET", "/admin/api/analytics/vip", &boss, "").await;
    assert_eq!((code, v["active"].clone()), (200, json!(0)));
    let (code, _, csv) = raw(&s.host, "GET", "/admin/api/export/ledger.csv", &moderator, "").await;
    assert_eq!(code, 403, "{csv}");
    let (code, head, csv) = raw(&s.host, "GET", "/admin/api/export/ledger.csv", &boss, "").await;
    assert_eq!(code, 200, "{csv}");
    assert!(head.contains("text/csv"));
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines[0], "id,at,user_id,username,delta,reason,reference");
    assert!(lines.iter().any(|l| l.contains(",ana,-500,buy cloth_blue,")), "{csv}");
    let (code, _, csv) = raw(&s.host, "GET", "/admin/api/export/players.csv", &boss, "").await;
    assert_eq!(code, 200);
    assert_eq!(csv.lines().count(), 4, "the header and three accounts: {csv}");
    let page = s.server.store.export_page(Export::Players, 0, now() + 1, 0, 2).await.unwrap();
    assert_eq!(page.len(), 2, "a page at a time");
    let (code, v) = request(&s.host, "GET", "/admin/api/calendar", &moderator, "").await;
    assert_eq!(code, 200, "{v}");
    assert!(s.server.store.audit_log(5).await.unwrap().iter().any(|a| a.action == "export"));
    // Any number in the query is refused or answered, never a sum that
    // overflows.
    // Nor dates so far away that walking their weeks and months would
    // never end.
    for query in [
        format!("?from={}", i64::MAX),
        format!("?from={}&to=0", i64::MIN),
        format!("?from={}&to={}", i64::MAX - 10, i64::MAX),
        "?from=400000000000000000&to=400000000000086400".to_string(),
        "?from=-86400&to=0".to_string(),
    ] {
        let path = format!("/admin/api/calendar{query}");
        let (code, v) = request(&s.host, "GET", &path, &moderator, "").await;
        assert_eq!(code, 400, "{query}: {v}");
    }
    let path = format!("/admin/api/export/ledger.csv?to={}", i64::MIN);
    let (code, _, csv) = raw(&s.host, "GET", &path, &boss, "").await;
    assert_eq!(code, 400, "{csv}");
}

/// The staff's portal counts players by what their game runs on and how it
/// was installed (the hello's client): online now and over the last days,
/// and shows a player's own.
#[tokio::test]
async fn the_portal_counts_players_by_platform_and_channel() {
    use snook_legend_proto::{Channel, ClientInfo, Platform};
    let s = start().await;
    let moderator = token(&s.host, "mod").await;
    user(&s.server, "ana", Role::Player).await;
    user(&s.server, "bob", Role::Player).await;
    let hello = |platform, channel| ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        rules: Rules::Brazilian,
        client: ClientInfo { platform, channel, version: "0.14.0".into(), arch: "aarch64".into() },
    };
    let mut ana = {
        let (ws, _) = connect_async(&s.url).await.unwrap();
        let mut c = Client { ws };
        c.send(hello(Platform::Android, Channel::GooglePlay)).await;
        c.send(ClientMsg::Login { username: "ana".into(), password: PASSWORD.into() }).await;
        c.expect("auth", |m| matches!(m, ServerMsg::AuthOk { .. })).await;
        c
    };
    // Bob signs in from a game before 0.14.0 (no client said): unknown.
    let _bob = Client::login(&s.url, "bob").await;
    let (code, v) = request(&s.host, "GET", "/admin/api/analytics/platforms", &moderator, "").await;
    assert_eq!(code, 200, "{v}");
    let row = |platform: &str, channel: &str| {
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["platform"] == platform && r["channel"] == channel)
            .cloned()
            .unwrap_or_else(|| panic!("no {platform}/{channel} in {v}"))
    };
    let android = row("android", "google_play");
    assert_eq!(
        (android["online"].clone(), android["days_7"].clone(), android["ever"].clone()),
        (json!(1), json!(1), json!(1))
    );
    assert_eq!(row("unknown", "unknown")["online"], 1);
    assert_eq!(v["online"], 2);
    // A player's page says what their game last ran on.
    let (code, v) = request(&s.host, "GET", "/admin/api/users/ana", &moderator, "").await;
    assert_eq!(code, 200);
    assert_eq!(
        (
            v["client"]["platform"].clone(),
            v["client"]["channel"].clone(),
            v["client"]["version"].clone()
        ),
        (json!("android"), json!("google_play"), json!("0.14.0"))
    );
    ana.send(ClientMsg::Logout).await;
}

/// The staff's portal lists the most active players of the last days
/// (0.14.4): their games, the days they signed in, the hours they were
/// online (only over a period those are kept for) and what they play on.
#[tokio::test]
async fn the_portal_lists_the_most_active_players() {
    use snook_legend_core::GameOverReason;
    use snook_legend_proto::{Channel, ClientInfo, Platform};
    use snook_legend_server::store::{MatchRecord, day_of};
    let s = start().await;
    let moderator = token(&s.host, "mod").await;
    let ana = user(&s.server, "ana", Role::Player).await;
    let bia = user(&s.server, "bia", Role::Player).await;
    user(&s.server, "cid", Role::Player).await;
    let t = now();
    // Ana beat Bia twice today (one rated) and lost to her forty days ago.
    for (winner, rated, ended_at) in [(0, true, t), (0, false, t), (1, true, t - 40 * 86_400)] {
        let m = MatchRecord {
            players: [ana, bia],
            winner,
            reason: GameOverReason::PocketedEight,
            rated,
            rules: Rules::Brazilian,
            delta: [0, 0],
            ratings_after: [1200, 1200],
            shots: 20,
            tournament: None,
            eight_win: true,
            runout: false,
            shutout: false,
            break_win: false,
            ended_at,
            replay: None,
            stats: Default::default(),
            abandoned: None,
            room: None,
            counts: true,
        };
        s.server.store.record_match(&m).await.unwrap().expect("stored");
    }
    // Ana is online, on her phone: signing in marks the day, and the
    // server sees her when it looks. Bia signed in on two other days.
    let _ana = {
        let (ws, _) = connect_async(&s.url).await.unwrap();
        let mut c = Client { ws };
        c.send(ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            rules: Rules::Brazilian,
            client: ClientInfo {
                platform: Platform::Android,
                channel: Channel::GooglePlay,
                version: "0.14.4".into(),
                arch: "aarch64".into(),
            },
        })
        .await;
        c.send(ClientMsg::Login { username: "ana".into(), password: PASSWORD.into() }).await;
        c.expect("auth", |m| matches!(m, ServerMsg::AuthOk { .. })).await;
        c
    };
    snook_legend_server::metrics::sample(&s.server, t).await;
    for day in [day_of(t), day_of(t) - 20] {
        s.server.store.mark_active(bia, day).await.unwrap();
    }

    let list = "/admin/api/analytics/active";
    let (code, _) = request(&s.host, "GET", list, "", "").await;
    assert_eq!(code, 401, "staff only");
    // The last 7 days when nothing is said, for moderators too.
    let (code, v) = request(&s.host, "GET", list, &moderator, "").await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(
        (v["days"].clone(), v["since"].clone(), v["hours_days"].clone(), v["total"].clone()),
        (json!(7), json!((day_of(t) - 6) * 86_400), json!(7), json!(2)),
        "{v}"
    );
    let names = |v: &Value| -> Vec<String> {
        v["players"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["username"].as_str().unwrap().to_string())
            .collect()
    };
    // Cid did nothing, and signing in to the portal (the moderator) is no
    // day in the game. Ana and Bia played the same games and signed in on
    // as many days, and Ana was seen online.
    assert_eq!(names(&v), ["ana", "bia"], "{v}");
    let ana = &v["players"][0];
    assert_eq!(
        *ana,
        json!({
            "username": "ana", "country": "BR", "role": "player", "online": true,
            "games": 2, "rated_games": 1, "wins": 2, "days_active": 1, "hours_online": 1,
            "last_game_at": t, "last_seen": ana["last_seen"], "platforms": ["android"],
        })
    );
    assert!(ana["last_seen"].as_i64() > Some(0));
    let bia = &v["players"][1];
    assert_eq!(
        (bia["games"].clone(), bia["wins"].clone(), bia["days_active"].clone()),
        (json!(2), json!(0), json!(1))
    );
    assert_eq!((bia["online"].clone(), bia["hours_online"].clone()), (json!(false), json!(0)));
    assert_eq!(bia["platforms"], json!([]));
    // A longer period: the earlier days, and nobody's hours, which are
    // kept for a week.
    let (code, v) = request(&s.host, "GET", &format!("{list}?days=30"), &moderator, "").await;
    assert_eq!(code, 200, "{v}");
    assert_eq!((v["days"].clone(), v["hours_days"].clone()), (json!(30), json!(7)));
    assert_eq!(names(&v), ["bia", "ana"], "the same games, a day more: {v}");
    assert_eq!(v["players"][0]["days_active"], 2);
    assert!(v["players"].as_array().unwrap().iter().all(|p| p.get("hours_online").is_none()));
    // The longest, 90 days, whatever is asked for; and only so many.
    let (code, v) =
        request(&s.host, "GET", &format!("{list}?days=5000&limit=1"), &moderator, "").await;
    assert_eq!(code, 200, "{v}");
    assert_eq!((v["days"].clone(), v["total"].clone()), (json!(90), json!(2)));
    assert_eq!(names(&v), ["bia"]);
    assert_eq!(
        (v["players"][0]["games"].clone(), v["players"][0]["wins"].clone()),
        (json!(3), json!(1))
    );
    let (code, v) =
        request(&s.host, "GET", &format!("{list}?days=0&limit=0"), &moderator, "").await;
    assert_eq!((code, v["days"].clone()), (200, json!(1)), "{v}");
    assert_eq!(names(&v).len(), 1);
}

/// The staff's portal lists who plays where (0.14.4): every platform and
/// way of installing an account has signed in with, not only the last, who
/// plays in more than one place, and the totals; a player's page has all of
/// theirs.
#[tokio::test]
async fn the_portal_lists_who_plays_where() {
    use snook_legend_proto::{Channel, ClientInfo, Platform};
    let s = start().await;
    let moderator = token(&s.host, "mod").await;
    user(&s.server, "ana", Role::Player).await;
    user(&s.server, "bia", Role::Player).await;
    user(&s.server, "bob", Role::Player).await;
    // Signs in with a game on a platform, installed a way.
    let sign_in = |name: &'static str, platform, channel| {
        let url = s.url.clone();
        async move {
            let (ws, _) = connect_async(&url).await.unwrap();
            let mut c = Client { ws };
            c.send(ClientMsg::Hello {
                version: PROTOCOL_VERSION,
                rules: Rules::Brazilian,
                client: ClientInfo {
                    platform,
                    channel,
                    version: "0.14.4".into(),
                    arch: "x86_64".into(),
                },
            })
            .await;
            c.send(ClientMsg::Login { username: name.into(), password: PASSWORD.into() }).await;
            c.expect("auth", |m| matches!(m, ServerMsg::AuthOk { .. })).await;
            c
        }
    };
    // Signs out, and waits for the server to close the connection.
    async fn leave(mut c: Client) {
        c.send(ClientMsg::Logout).await;
        let gone = async { while let Some(Ok(_)) = c.ws.next().await {} };
        tokio::time::timeout(Duration::from_secs(20), gone).await.expect("signed out");
    }
    // Ana: the Microsoft Store's game, then the .msi's (twice), then her
    // phone, where she stays. Bia: Flathub's. Bob: a game before 0.14.0.
    leave(sign_in("ana", Platform::Windows, Channel::MicrosoftStore).await).await;
    leave(sign_in("ana", Platform::Windows, Channel::Msi).await).await;
    leave(sign_in("ana", Platform::Windows, Channel::Msi).await).await;
    let _ana = sign_in("ana", Platform::Android, Channel::GooglePlay).await;
    leave(sign_in("bia", Platform::Linux, Channel::Flatpak).await).await;
    let _bob = Client::login(&s.url, "bob").await;

    // Ana's page: the three, with the latest as before.
    let (code, v) = request(&s.host, "GET", "/admin/api/users/ana", &moderator, "").await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["client"]["channel"], "google_play");
    let games = |list: &Value| -> Vec<(String, String, i64)> {
        list.as_array()
            .unwrap()
            .iter()
            .map(|g| {
                (
                    g["platform"].as_str().unwrap().to_string(),
                    g["channel"].as_str().unwrap().to_string(),
                    g["sign_ins"].as_i64().unwrap(),
                )
            })
            .collect()
    };
    let mut hers = games(&v["clients"]);
    assert_eq!(hers.len(), 3, "{v}");
    assert_eq!(v["clients"][0]["version"], "0.14.4");
    assert_eq!(v["clients"][0]["arch"], "x86_64");
    let (first, last) =
        (v["clients"][0]["first_seen"].as_i64().unwrap(), v["clients"][0]["last_seen"].as_i64());
    assert!(first > 0 && last >= Some(first), "{v}");
    // (Within the same second their order is the alphabet's.)
    hers.sort();
    assert_eq!(
        hers,
        vec![
            ("android".into(), "google_play".into(), 1),
            ("windows".into(), "microsoft_store".into(), 1),
            ("windows".into(), "msi".into(), 2),
        ]
    );
    let (_, v) = request(&s.host, "GET", "/admin/api/users/bob", &moderator, "").await;
    assert_eq!(v["clients"], json!([]), "a game that doesn't say is none");
    assert_eq!(v["client"]["platform"], "unknown");

    // The list, for moderators too.
    let list = "/admin/api/analytics/platforms/players";
    let (code, _) = request(&s.host, "GET", list, "", "").await;
    assert_eq!(code, 401, "staff only");
    let (code, v) = request(&s.host, "GET", list, &moderator, "").await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(
        (v["total"].clone(), v["page"].clone(), v["per_page"].clone()),
        (json!(2), json!(0), json!(50))
    );
    let names = |v: &Value| -> Vec<String> {
        v["players"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["username"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(names(&v), ["bia", "ana"], "the latest sign-in first: {v}");
    let ana = &v["players"][1];
    assert_eq!(
        (ana["country"].clone(), ana["online"].clone(), ana["sign_ins"].clone()),
        (json!("BR"), json!(true), json!(4))
    );
    assert!(
        ana["first_seen"].as_i64() > Some(0)
            && ana["last_seen"].as_i64() >= ana["first_seen"].as_i64()
    );
    assert_eq!(games(&ana["clients"]).len(), 3);
    assert_eq!(v["players"][0]["online"], false);
    assert_eq!(games(&v["players"][0]["clients"]), vec![("linux".into(), "flatpak".into(), 1)]);
    assert_eq!(
        v["totals"],
        json!({
            "accounts": 2, "multi_platform": 1, "multi_channel": 1,
            "combinations": [{ "platforms": ["windows", "android"], "accounts": 1 }],
        })
    );
    // The filters, the search, the orders and the pages.
    for (query, expected) in [
        ("?multi_platform=1", vec!["ana"]),
        ("?multi_channel=1", vec!["ana"]),
        ("?multi_platform=1&platform=linux", vec![]),
        ("?platform=linux", vec!["bia"]),
        ("?platform=windows&channel=msi", vec!["ana"]),
        ("?platform=android&channel=msi", vec![]),
        ("?channel=flatpak", vec!["bia"]),
        ("?q=BI", vec!["bia"]),
        ("?q=bob", vec![]),
        ("?sort=name", vec!["ana", "bia"]),
        ("?sort=platforms", vec!["ana", "bia"]),
        ("?sort=sign_ins", vec!["ana", "bia"]),
        ("?platform=amiga&sort=name", vec!["ana", "bia"]),
    ] {
        let (code, v) = request(&s.host, "GET", &format!("{list}{query}"), &moderator, "").await;
        assert_eq!(code, 200, "{query}: {v}");
        assert_eq!(names(&v), expected, "{query}");
        assert_eq!(v["total"], expected.len(), "{query}");
        assert_eq!(v["totals"]["accounts"], 2, "the totals are of everyone: {query}");
    }
    let (_, v) = request(&s.host, "GET", &format!("{list}?page=1"), &moderator, "").await;
    assert_eq!((names(&v).len(), v["total"].clone(), v["page"].clone()), (0, json!(2), json!(1)));
}

#[tokio::test]
async fn promotions_are_kept() {
    let store = Store::memory();
    let codes = vec!["cloth_blue".to_string()];
    let none: Vec<String> = Vec::new();
    let p = NewPromotion {
        title: "Sale",
        kind: "discount",
        percent: 20,
        codes: &codes,
        categories: &none,
        starts_at: 10,
        ends_at: 20,
        by: 0,
        at: 5,
    };
    let id = store.add_promotion(&p).await.unwrap();
    assert!(store.update_promotion(id, &NewPromotion { percent: 25, ..p.clone() }).await.unwrap());
    let list = store.promotions(10).await.unwrap();
    assert_eq!((list[0].percent, list[0].codes.clone()), (25, codes.clone()));
    assert!(store.cancel_promotion(id, 12).await.unwrap());
    assert!(!store.cancel_promotion(id, 13).await.unwrap());
    assert!(!store.update_promotion(id, &p).await.unwrap(), "called off");
}
