//! A local server full of made-up players, for screenshots of the game's
//! online screens (see docs/UX.md, "Screenshots of every screen").
//!
//! `cargo run -p snook_legend_server --example ux_seed -- [port] [tokens.txt]`
//!
//! Keeps everything in memory. Creates the account `Ana` (VIP, coins,
//! items, achievements of every metal, friends, direct messages, an inbox,
//! a history and a rating graph) and a few dozen others, then keeps some of
//! them signed in (the lounge's players, an open table and a tournament).
//! The session tokens are written to `tokens.txt` as `name=token` lines,
//! to put in the game's `settings.ini` (`token=`, `token_server=`).
//!
//! For the staff portal (the website's `/admin`): with `SNOOK_LEGEND_ADMINS`
//! naming one of these accounts (`Ana`), it is an administrator and a
//! portal session for it is written to `portal-tokens.txt` (beside
//! `tokens.txt`, `name=token`: the token goes in the tab's
//! `sessionStorage`, key `snook-legend-admin`). The accounts come from
//! addresses of the documentation ranges (two of them share one), the
//! lounge shows a month of activity, a few reports wait, and the players
//! say what they play on (some on more than one platform, some with the
//! game installed more than one way, a few with a game too old to say).

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use snook_legend_proto::{
    Channel, ClientInfo, ClientMsg, PROTOCOL_VERSION, Platform, Role, Rules, ServerMsg,
};
use snook_legend_server::store::{DmQuote, MatchRecord, NewUser, SessionKind};
use snook_legend_server::{Config, Server, inbox, new_token, now, serve, token_hash};
use tokio::net::TcpListener;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

const PASSWORD: &str = "secret123";

/// The address each account was made from and connects from (RFC 5737's
/// documentation ranges; Mehmet and Tomasz share one).
fn address(k: usize) -> String {
    match k {
        8 | 13 => "203.0.113.77".into(),
        k if k % 3 == 0 => format!("192.0.2.{}", 10 + k),
        k if k % 3 == 1 => format!("198.51.100.{}", 20 + k),
        k => format!("203.0.113.{}", 30 + k),
    }
}

const PLAYERS: &[(&str, &str, i32)] = &[
    ("Ana", "BR", 1684),
    ("Bruno", "BR", 1530),
    ("Kenji", "JP", 2540),
    ("Olga", "UA", 1455),
    ("Maximilian_Großmann", "DE", 2120),
    ("Fatima", "MA", 1390),
    ("Lucas", "PT", 1288),
    ("Sofia", "AR", 1960),
    ("Mehmet", "TR", 1344),
    ("Priya", "IN", 1501),
    ("Jean-Pierre", "FR", 1477),
    ("Wei", "CN", 2330),
    ("Aisha", "EG", 1230),
    ("Tomasz", "PL", 1409),
    ("Emma", "GB", 1655),
    ("Diego", "MX", 1366),
    ("Ingrid", "NO", 1802),
    ("Yusuf", "SA", 1318),
    ("Chloé", "CA", 1444),
    ("Luca", "IT", 1599),
    ("Hana", "KR", 2790),
    ("Rafael", "ES", 1205),
    ("Sven", "SE", 1489),
    ("Nadia", "RU", 1377),
];

/// A game on a platform, installed a way, of this version.
fn game(platform: Platform, channel: Channel) -> ClientInfo {
    let arch = if platform == Platform::Android { "aarch64" } else { "x86_64" };
    ClientInfo { platform, channel, version: env!("CARGO_PKG_VERSION").into(), arch: arch.into() }
}

/// The game each player in the lounge signs in with (their place in
/// [`PLAYERS`]): every platform and way of installing, and every fifth an
/// older game that doesn't say what it runs on.
fn game_of(k: usize) -> ClientInfo {
    use Channel as C;
    use Platform as P;
    const GAMES: [(Platform, Channel); 7] = [
        (P::Windows, C::Msi),
        (P::Android, C::GooglePlay),
        (P::Windows, C::MicrosoftStore),
        (P::Linux, C::Flatpak),
        (P::Macos, C::Archive),
        (P::Android, C::Apk),
        (P::Linux, C::Archive),
    ];
    if k.is_multiple_of(5) {
        return ClientInfo::default();
    }
    let (platform, channel) = GAMES[k % GAMES.len()];
    game(platform, channel)
}

/// What some of them signed in with before (the portal's "who plays
/// where"): the player's place in [`PLAYERS`], the platform, the way of
/// installing, since how many days ago and how many sign-ins. Ana plays on
/// her computer (from the Microsoft Store, and the .msi before it) and on
/// her phone; Wei on three platforms; some have only ever had one game, and
/// some none that says.
const EARLIER: &[(usize, Platform, Channel, i64, i64)] = &[
    (0, Platform::Windows, Channel::Msi, 30, 6),
    (0, Platform::Windows, Channel::MicrosoftStore, 26, 17),
    (0, Platform::Android, Channel::GooglePlay, 12, 41),
    (1, Platform::Windows, Channel::Msi, 20, 9),
    (2, Platform::Windows, Channel::Msi, 28, 22),
    (4, Platform::Linux, Channel::Archive, 25, 4),
    (4, Platform::Windows, Channel::Archive, 18, 3),
    (7, Platform::Android, Channel::Apk, 9, 5),
    (11, Platform::Macos, Channel::Archive, 27, 12),
    (11, Platform::Windows, Channel::MicrosoftStore, 21, 8),
    (11, Platform::Android, Channel::GooglePlay, 5, 2),
    (14, Platform::Linux, Channel::Flatpak, 15, 7),
    (16, Platform::Windows, Channel::MicrosoftStore, 19, 14),
    (17, Platform::Android, Channel::GooglePlay, 8, 3),
    (19, Platform::Macos, Channel::Archive, 23, 10),
    (19, Platform::Android, Channel::GooglePlay, 6, 2),
    (21, Platform::Linux, Channel::Development, 11, 30),
    (22, Platform::Windows, Channel::Msi, 4, 1),
];

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let port: u16 = args.next().and_then(|p| p.parse().ok()).unwrap_or(7878);
    let tokens_path = args.next().unwrap_or_else(|| "tokens.txt".into());
    let addr = format!("127.0.0.1:{port}").parse().unwrap();
    let mut config = Config { bind: addr, ..Config::default() };
    config.settings.max_connections_per_ip = 200;
    // The lounge's players below say where they connect from (a proxy's
    // header, believed from this computer).
    config.client_ip_header = Some("x-forwarded-for".into());
    // The staff portal against these players (`npm run dev` in the
    // website's repository): its origin, and who signs in to it.
    config.admin_origin = std::env::var("SNOOK_LEGEND_ADMIN_ORIGIN").ok();
    // E-mails (a forgotten password, a confirmation) go to the log, with
    // their links.
    config.mail = snook_legend_server::mail::MailSetup::Outbox;
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            std::env::var("RUST_LOG")
                .unwrap_or_else(|_| "warn,snook_legend_server::mail=info".into()),
        )
        .try_init();
    config.admins = std::env::var("SNOOK_LEGEND_ADMINS")
        .map(|v| v.split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect())
        .unwrap_or_default();
    let server = Server::new(config).await.unwrap();
    let store = &server.store;
    let t0 = now();
    let hash = server.hash_password(PASSWORD).await.unwrap();
    let mut ids = Vec::new();
    for (k, (name, country, rating)) in PLAYERS.iter().enumerate() {
        let ip = address(k);
        let user = NewUser {
            username: name,
            password_hash: &hash,
            country,
            rating: *rating,
            role: Role::Player,
            ip: &ip,
            minor: Some(false),
        };
        let u = store.create_user(&user).await.unwrap().expect("a new account");
        ids.push(u.id);
    }
    let ana = ids[0];
    // Tokens for every account (the game signs in with them).
    let mut tokens = String::new();
    for (k, (name, ..)) in PLAYERS.iter().enumerate() {
        let token = new_token();
        store
            .create_session(&token_hash(&token), ids[k], SessionKind::Game, t0, t0 + 86_400 * 30)
            .await
            .unwrap();
        tokens.push_str(&format!("{name}={token}\n"));
    }
    std::fs::write(&tokens_path, tokens).unwrap();
    // The staff portal: an administrator's session (no two-step sign-in).
    let mut portal = String::new();
    for (k, (name, ..)) in PLAYERS.iter().enumerate() {
        if server.config.admins.iter().any(|a| a.eq_ignore_ascii_case(name)) {
            store.set_role(ids[k], Role::Admin).await.unwrap();
            let token = new_token();
            store
                .create_session(&token_hash(&token), ids[k], SessionKind::Admin, t0, t0 + 8 * 3600)
                .await
                .unwrap();
            portal.push_str(&format!("{name}={token}\n"));
        }
    }
    if !portal.is_empty() {
        let path = std::path::Path::new(&tokens_path).with_file_name("portal-tokens.txt");
        std::fs::write(&path, portal).unwrap();
    }
    // The games they signed in with before today, each from its first day
    // to yesterday.
    for &(k, platform, channel, days, sign_ins) in EARLIER {
        let client = game(platform, channel);
        for n in 0..sign_ins {
            let at = t0 - days * 86_400 + n * (days - 1) * 86_400 / sign_ins;
            store.record_client(ids[k], &client, at).await.unwrap();
        }
    }
    // A month of the lounge hour by hour (the portal's activity, peak
    // hours, retention): busier in Brazil's evenings and at weekends.
    {
        let now_hour = snook_legend_server::store::hour_of(t0);
        for h in now_hour - 24 * 28..now_hour {
            let local = (h - 3).rem_euclid(24);
            let weekday = ((h - 3).div_euclid(24) + 4).rem_euclid(7);
            let evening =
                [1, 1, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 4, 5, 5, 6, 7, 9, 11, 13, 14, 12, 7];
            let weekend = if weekday == 0 || weekday == 6 { 3 } else { 0 };
            let n = (evening[local as usize] + weekend + (h % 3) as usize).min(ids.len());
            let users: Vec<i64> =
                ids.iter().cycle().skip(h as usize % ids.len()).take(n).copied().collect();
            let players = n as u32 + (h % 4) as u32;
            store.sample_online(h, &users, players, players / 2).await.unwrap();
            // Online that hour, so signed in that day (the most active).
            for &user in &users {
                store.mark_active(user, h.div_euclid(24)).await.unwrap();
            }
        }
    }
    // Reports waiting for the staff.
    {
        use snook_legend_server::store::NewReport;
        let reports = [
            (3, 12, "Harassment", "Kept insulting me after the game."),
            (9, 7, "Cheating or abuse", "Lost on purpose to his friend three times."),
            (15, 22, "Offensive name", ""),
            (4, 12, "Spam", "Posting the same link in the lounge."),
            (19, 10, "Harassment", "Rude in the table chat."),
        ];
        for (k, (from, to, reason, details)) in reports.iter().enumerate() {
            let r = NewReport {
                reporter: ids[*from],
                target: ids[*to],
                reason: reason.to_string(),
                details: details.to_string(),
                context: String::new(),
                at: t0 - 1_800 * (k as i64 + 1),
            };
            store.create_report_with_game(&r, None, None).await.unwrap();
        }
    }

    // Ana: coins, VIP, XP, a status, an avatar.
    store.credit(ana, 12_450, "staff", None, t0).await.unwrap();
    store.set_vip(ana, t0 + 86_400 * 21, true).await.unwrap();
    // Her cue's record (the profile's Numbers, its cue card).
    let cue = snook_legend_proto::shop::Category::Cue.default_item();
    for g in 0..24u32 {
        store.add_cue_game(ana, cue, g % 3 != 1, 4 + g % 4).await.unwrap();
    }
    store.add_xp(ana, 18_400).await.unwrap();
    store.set_status_message(ana, "Training for the cup 🎱").await.unwrap();
    // Shot analyses (the profile's Analysis, VIP): Ana's with her weeks,
    // and everyone's (the leagues' numbers come from them).
    {
        use snook_legend_proto::analysis::{ShotAnalysis, ShotKind, Tally};
        let shots = |seed: u32| {
            let t = |a: u32, m: u32| Tally { attempts: a, made: m.min(a) };
            let mut a = ShotAnalysis { games: 30 + seed % 20, ..Default::default() };
            for (k, p) in a.pockets.iter_mut().enumerate() {
                let n = 30 + (k as u32 * 7 + seed) % 15;
                *p = t(n, n * (45 + (k as u32 * 11 + seed * 3) % 35) / 100);
            }
            // Straight, cuts, thin, bank, kick, combination, jump, massé, break.
            let sizes = [60, 70, 40, 20, 18, 9, 6, 4, 3, 21];
            let rates = [82, 64, 45, 26, 38, 30, 33, 25, 30, 60];
            for (k, kind) in ShotKind::ALL.iter().enumerate() {
                let n = sizes[k] + seed % 5;
                a.kinds[kind.index()] = t(n, n * (rates[k] + seed % 7) / 100);
            }
            a.distances = [t(80, 60), t(78, 44), t(39, 14)];
            a.safeties = t(25, 12 + seed % 8);
            for (k, cell) in a.heat.iter_mut().enumerate() {
                let n = (k as u32 * 37 + seed * 11) % 9;
                *cell = t(n, n * 3 / 5);
            }
            a
        };
        for (k, &id) in ids.iter().enumerate() {
            store.add_shot_analysis(id, &shots(k as u32 + 7)).await.unwrap();
        }
        let week = snook_legend_proto::advanced::week_of(t0);
        for k in 0..8 {
            store.add_shot_week(ana, week - 7 + k, 40, 18 + (k as u32 * 5) % 14).await.unwrap();
        }
    }
    // Every other item of the shop.
    for (k, item) in snook_legend_proto::shop::ITEMS.iter().enumerate() {
        if k % 3 == 0 {
            let _ = store.grant_item(ana, item.code, "staff", t0 - k as i64 * 3600).await;
        }
    }
    // Achievements of every metal (about two thirds of them).
    let codes: Vec<&str> = snook_legend_proto::ACHIEVEMENTS
        .iter()
        .enumerate()
        .filter(|(k, _)| k % 3 != 2)
        .map(|(_, a)| a.code)
        .collect();
    store.add_achievements(ana, &codes, t0 - 86_400).await.unwrap();
    for (k, &id) in ids.iter().enumerate().skip(1) {
        let some: Vec<&str> = snook_legend_proto::ACHIEVEMENTS
            .iter()
            .enumerate()
            .filter(|(j, _)| (j + k) % 4 == 0)
            .map(|(_, a)| a.code)
            .collect();
        store.add_achievements(id, &some, t0 - 86_400).await.unwrap();
        store.add_xp(id, 900 * k as u32).await.unwrap();
    }
    // Medals of the tournaments against the computer.
    use snook_legend_proto::cup::{Format, Medal};
    for (cup, place, format) in [
        (1, 1, Format::Knockout),
        (2, 2, Format::Knockout),
        (3, 1, Format::Arena),
        (4, 3, Format::Arena),
    ] {
        store.add_cup_medal(ana, &Medal { cup, format, place }, t0).await.unwrap();
    }
    // Friends: some accepted, one asking.
    for &f in &ids[1..8] {
        store.friend_request(ana, f, t0).await.unwrap();
        store.friend_accept(f, ana).await.unwrap();
    }
    store.friend_request(ids[9], ana, t0).await.unwrap();
    // Games: a history and a rating graph for Ana, results for the others.
    let reasons = [
        snook_legend_core::GameOverReason::PocketedEight,
        snook_legend_core::GameOverReason::EightPocketedEarly,
        snook_legend_core::GameOverReason::EightInWrongPocket,
    ];
    let mut rating = 1500;
    // (Nine rated games under the official rules: the next one ends the
    // provisional ones, and shows the league they were worth.)
    for g in 0..44u32 {
        let opp = ids[1 + (g as usize * 7) % (ids.len() - 1)];
        let ana_wins = g % 3 != 1;
        let delta = if ana_wins { 9 + (g % 7) as i32 } else { -(6 + (g % 5) as i32) };
        rating += delta;
        let record = MatchRecord {
            players: [ana, opp],
            winner: if ana_wins { 0 } else { 1 },
            reason: reasons[g as usize % reasons.len()],
            rated: g % 5 != 4,
            rules: if g % 4 == 3 { Rules::Official } else { Rules::Brazilian },
            delta: [delta, -delta],
            ratings_after: [rating, 1500 - delta],
            shots: 20 + g % 17,
            tournament: None,
            eight_win: ana_wins,
            runout: g % 11 == 0,
            shutout: g % 13 == 0,
            break_win: false,
            ended_at: t0 - (36 - g as i64) * 7_200,
            replay: None,
            // Her numbers (the profile's Numbers).
            stats: [
                snook_legend_core::stats::ShotStats {
                    shots: 20 + g % 17,
                    potting_shots: 7 + g % 5,
                    balls: 8 + g % 6,
                    fouls: g % 3,
                    best_run: 2 + g % 6,
                    ..Default::default()
                },
                Default::default(),
            ],
            abandoned: None,
            room: None,
            counts: true,
        };
        let _ = store.record_match(&record).await;
    }
    // Enough for everyone to be past the provisional games, each at the
    // rating of the list (every league but the last has someone).
    for g in (0..240usize).rev() {
        let (ka, kb) = (1 + g % (ids.len() - 1), 1 + (g * 5 + 3) % (ids.len() - 1));
        let (a, b) = (ids[ka], ids[kb]);
        if a == b {
            continue;
        }
        let record = MatchRecord {
            players: [a, b],
            winner: g % 2,
            reason: snook_legend_core::GameOverReason::PocketedEight,
            rated: true,
            rules: if g % 3 == 0 { Rules::Official } else { Rules::Brazilian },
            delta: if g % 2 == 0 { [12, -12] } else { [-12, 12] },
            ratings_after: [PLAYERS[ka].2, PLAYERS[kb].2],
            shots: 25,
            tournament: None,
            eight_win: true,
            runout: false,
            shutout: false,
            break_win: false,
            ended_at: t0 - g as i64 * 3_600,
            replay: None,
            stats: Default::default(),
            abandoned: None,
            room: None,
            counts: true,
        };
        let _ = store.record_match(&record).await;
    }
    // Direct messages.
    let dms = [
        (1, "Good game yesterday! Rematch tonight?"),
        (0, "Sure, after dinner. 9 pm?"),
        (1, "Deal 👍"),
        (2, "That bank shot on the 8 was unreal."),
        (4, "Hallo Ana! Turnier am Samstag?"),
        // (Links: the game's own, and between adult friends another site's.)
        (
            1,
            "Look at this one: youtube.com/watch?v=trickshot8 and my page snooklegend.app/player/Bruno",
        ),
    ];
    for (k, (who, text)) in dms.iter().enumerate() {
        let (from, to) = match who {
            0 => (ana, ids[1]),
            n => (ids[*n], ana),
        };
        let _ = store.dm_send(from, to, text, t0 - 3_000 + k as i64 * 60, None).await;
    }
    // A long conversation (several pages), its last messages answering
    // earlier ones.
    let long = ids[2];
    let mut quoted = None;
    for k in 0..140i64 {
        let (from, to) = if k % 3 == 0 { (ana, long) } else { (long, ana) };
        let text = match k % 4 {
            0 => format!("Message {k}: how did you get out of that snooker?"),
            1 => format!("Message {k}: two cushions, a little left English 🎱"),
            2 => format!("Message {k}: nice"),
            _ => format!(
                "Message {k}: the cloth on the new table is faster than I thought, so I hit it softer and let the cue ball run"
            ),
        };
        let reply = quoted.take_if(|_| k >= 134);
        let sent = store.dm_send(from, to, &text, t0 - 90_000 + k * 600, reply.as_ref()).await;
        if let Ok(m) = sent {
            let quote = DmQuote { id: m.id, from: m.from, text: m.text };
            quoted = Some(quote);
        }
    }
    // The inbox.
    use snook_legend_proto::inbox::Kind;
    inbox::send(
        &server,
        ana,
        inbox::New::game(Kind::StaffMessage)
            .text("Welcome to season 4! The weekly cup now plays on Saturdays at 20:00.")
            .from("Ana")
            .important()
            .pinned_until(t0 + 86_400 * 7),
    )
    .await;
    inbox::send(&server, ana, inbox::New::game(Kind::Achievement { code: codes[3].into() })).await;
    inbox::send(
        &server,
        ana,
        inbox::New::game(Kind::Warning).text("Please keep the lounge chat friendly."),
    )
    .await;
    inbox::send(&server, ana, inbox::New::game(Kind::Maintenance { at: t0 + 7_200, minutes: 15 }))
        .await;

    // Auctions: three going on (one with bids), one over.
    let items: Vec<&str> = snook_legend_proto::shop::ITEMS
        .iter()
        .enumerate()
        .filter(|(k, _)| k % 3 != 0)
        .map(|(_, i)| i.code)
        .step_by(7)
        .take(4)
        .collect();
    for (k, code) in items.iter().enumerate() {
        let ends_at = if k == 3 { t0 - 3_600 } else { t0 + 3_600 * (2 + 20 * k as i64) };
        let id = store
            .add_auction(&snook_legend_server::store::NewAuction {
                code,
                starts_at: t0 - 86_400,
                ends_at,
                min_bid: 500 * (k as i64 + 1),
                min_increment: 50,
                by: ana,
                at: t0 - 86_400,
            })
            .await
            .unwrap();
        if k % 2 == 0 {
            store.credit(ids[2], 50_000, "staff", None, t0).await.unwrap();
            let _ = store.bid(id, ids[2], 900 * (k as i64 + 1), t0 - 600, 120, 120).await;
        }
    }
    // The supporters in the credits.
    for &id in [ana, ids[2], ids[4], ids[10], ids[16]].iter() {
        store.set_vip(id, t0 + 86_400 * 30, true).await.unwrap();
        store.set_credits(id, true, t0).await.unwrap();
    }

    let listener = TcpListener::bind(addr).await.unwrap();
    tokio::spawn(serve(listener, server.clone()));
    snook_legend_server::spawn_background(server.clone());
    // A player who just became VIP: the lounge's chat says it, in gold.
    server.with(|l| l.announce_vip("Kenji"));
    println!("ux_seed: ws://{addr}/ws (tokens in {tokens_path})");

    // Some of them in the lounge: one opens a table, one a tournament.
    let url = format!("ws://{addr}/ws");
    for (k, (name, ..)) in PLAYERS.iter().enumerate().skip(1).take(14) {
        let url = url.clone();
        let name = name.to_string();
        tokio::spawn(async move {
            use tokio_tungstenite::tungstenite::client::IntoClientRequest;
            let mut request = url.as_str().into_client_request().unwrap();
            request.headers_mut().insert("x-forwarded-for", address(k).parse().unwrap());
            let Ok((mut ws, _)) = connect_async(request).await else { return };
            let send = |m: ClientMsg| Message::text(m.to_json());
            let _ = ws
                .send(send(ClientMsg::Hello {
                    version: PROTOCOL_VERSION,
                    rules: Rules::Brazilian,
                    client: game_of(k),
                }))
                .await;
            let _ = ws
                .send(send(ClientMsg::Login { username: name.clone(), password: PASSWORD.into() }))
                .await;
            tokio::time::sleep(Duration::from_millis(400)).await;
            match k {
                3 | 6 => {
                    let rules = if k == 3 { Rules::Brazilian } else { Rules::Official };
                    let _ = ws
                        .send(send(ClientMsg::OpenTable { rated: k == 3, rules, password: None }))
                        .await;
                }
                5 => {
                    let _ = ws
                        .send(send(ClientMsg::CreateTournament {
                            name: "Friday night knockout".into(),
                            size: 8,
                            rated: true,
                            rules: Rules::Brazilian,
                            password: None,
                            entry_fee: 0,
                            format: Default::default(),
                        }))
                        .await;
                }
                // (VIPs: their lines styled.)
                2 => {
                    let text = "*Good luck* everyone, __have fun__ ~~or not~~ [blue]see you[/]";
                    let _ = ws.send(send(ClientMsg::Chat { text: text.into() })).await;
                    tokio::time::sleep(Duration::from_millis(1200)).await;
                    let text = "Anyone up for a **rated** game? [gold]Brazilian rules[/]";
                    let _ = ws.send(send(ClientMsg::Chat { text: text.into() })).await;
                    tokio::time::sleep(Duration::from_millis(1200)).await;
                    // (A link to the game's site: lit, it opens.)
                    let text = "This week's leaders: snooklegend.app/ranking";
                    let _ = ws.send(send(ClientMsg::Chat { text: text.into() })).await;
                    // A poll, that the others vote in.
                    let question = "Which rules for Friday's tournament?".to_string();
                    let options = ["Brazilian", "Official (WPA)", "Both, two brackets"]
                        .map(String::from)
                        .to_vec();
                    let _ = ws.send(send(ClientMsg::CreatePoll { question, options })).await;
                }
                _ => {}
            }
            // A ping now and then, or the server lets them go when idle (and
            // the lounge empties in a long run of screenshots).
            let mut tick = tokio::time::interval(Duration::from_secs(25));
            loop {
                tokio::select! {
                    m = ws.next() => {
                        let Some(Ok(m)) = m else { break };
                        // Wei, Aisha and Tomasz take any invitation and greet the table
                        // (the screenshots of an online game, its chat).
                        let Message::Text(text) = m else { continue };
                        let Ok(msg) = snook_legend_proto::parse_server(&text) else { continue };
                        // Everyone votes in the poll (not all the same way).
                        if let ServerMsg::Chat { line } = &msg
                            && let Some(poll) = &line.poll
                        {
                            let option = Some((k % 5).min(poll.options.len() - 1) as u8 % 3);
                            let vote = ClientMsg::VotePoll { id: line.id, option };
                            let _ = ws.send(send(vote)).await;
                        }
                        // Emma and Sofia take one too, and give the game
                        // up at once (the end of a rated game: the league's
                        // bar, and a new league's ceremony).
                        let resigns = ["Emma", "Sofia"].contains(&name.as_str());
                        if !resigns && !["Wei", "Aisha", "Tomasz"].contains(&name.as_str()) {
                            continue;
                        }
                        match msg {
                            ServerMsg::Invited { from, .. } => {
                                let _ = ws.send(send(ClientMsg::AnswerInvite { from, accept: true })).await;
                            }
                            ServerMsg::MatchStarted { .. } if resigns => {
                                tokio::time::sleep(Duration::from_millis(2500)).await;
                                let _ = ws.send(send(ClientMsg::Resign)).await;
                            }
                            ServerMsg::MatchStarted { .. } => {
                                for text in ["Good luck, have fun!", "Nice break 👏"] {
                                    let text = text.to_string();
                                    let _ = ws.send(send(ClientMsg::MatchChat { text })).await;
                                }
                            }
                            // The game's window closed: resign and go back
                            // to the lounge, free for the next screenshot.
                            ServerMsg::OpponentConnection { connected: false, .. } => {
                                let _ = ws.send(send(ClientMsg::Resign)).await;
                                let _ = ws.send(send(ClientMsg::LeaveMatch)).await;
                            }
                            ServerMsg::MatchEnded { .. } | ServerMsg::OpponentLeft => {
                                let _ = ws.send(send(ClientMsg::LeaveMatch)).await;
                            }
                            _ => {}
                        }
                    }
                    _ = tick.tick() => { let _ = ws.send(send(ClientMsg::Ping)).await; }
                }
            }
        });
    }
    std::future::pending::<()>().await;
}
