//! The shop's payment events (as Stripe sends them) and purchases.

use serde_json::json;
use snook_legend_proto::Role;
use snook_legend_proto::shop::VIP_MONTHLY_COINS;
use snook_legend_server::shop::apply_event;
use snook_legend_server::store::NewUser;
use snook_legend_server::{Config, Server, now};

async fn setup() -> (std::sync::Arc<Server>, i64) {
    let server = Server::new(Config::default()).await.unwrap();
    let user = server
        .store
        .create_user(&NewUser {
            username: "alice",
            password_hash: "h",
            country: "BR",
            rating: 1200,
            role: Role::Player,
            ip: "1.2.3.4",
            minor: None,
        })
        .await
        .unwrap()
        .unwrap();
    (server, user.id)
}

fn checkout(user: i64, status: &str, kind: &str) -> serde_json::Value {
    json!({
        "type": kind,
        "data": { "object": {
            "id": "cs_1", "mode": "payment", "payment_status": status,
            "client_reference_id": user.to_string(), "customer": "cus_9",
            "payment_intent": "pi_7", "amount_total": 990, "currency": "brl",
            "metadata": { "pack": "coins_1200", "user_id": user.to_string() }
        }}
    })
}

#[tokio::test]
async fn coin_packs_are_credited_once_and_taken_back_on_refund() {
    let (server, id) = setup().await;
    // Pix: the session completes unpaid, coins arrive when the payment does.
    apply_event(&server, &checkout(id, "unpaid", "checkout.session.completed")).await.unwrap();
    assert_eq!(server.store.wallet(id).await.unwrap().coins, 0);
    let paid = checkout(id, "paid", "checkout.session.async_payment_succeeded");
    apply_event(&server, &paid).await.unwrap();
    apply_event(&server, &paid).await.unwrap(); // delivered twice
    let w = server.store.wallet(id).await.unwrap();
    assert_eq!(w.coins, 1300, "1200 + 100 bonus, once");
    assert_eq!(w.stripe_customer.as_deref(), Some("cus_9"));
    let refund =
        json!({ "type": "charge.refunded", "data": { "object": { "payment_intent": "pi_7" } } });
    apply_event(&server, &refund).await.unwrap();
    apply_event(&server, &refund).await.unwrap();
    assert_eq!(server.store.wallet(id).await.unwrap().coins, 0);
}

#[tokio::test]
async fn vip_invoices_extend_vip_and_bring_coins() {
    let (server, id) = setup().await;
    server.store.set_stripe_customer(id, "cus_9", true).await.unwrap();
    let end = now() + 30 * 86_400;
    let invoice = json!({
        "type": "invoice.paid",
        "data": { "object": {
            "id": "in_1", "customer": "cus_9", "subscription": "sub_1", "amount_paid": 1490, "currency": "brl",
            "lines": { "data": [ { "period": { "end": end } } ] }
        }}
    });
    apply_event(&server, &invoice).await.unwrap();
    apply_event(&server, &invoice).await.unwrap();
    let w = server.store.wallet(id).await.unwrap();
    assert!(w.vip_until > end);
    assert_eq!(w.coins, VIP_MONTHLY_COINS as i64);
    // Cancelled now: VIP ends now (the period paid for is taken back)...
    let deleted = json!({
        "type": "customer.subscription.deleted",
        "data": { "object": { "customer": "cus_9", "ended_at": now(), "current_period_end": end } }
    });
    apply_event(&server, &deleted).await.unwrap();
    assert!(server.store.wallet(id).await.unwrap().vip_until <= now());
    // ...but not VIP from elsewhere (a month given, here by the staff); the
    // newer API has the period's end on the item.
    server.store.add_vip(id, now(), 10 * 86_400).await.unwrap();
    let deleted = json!({
        "type": "customer.subscription.deleted",
        "data": { "object": {
            "customer": "cus_9", "ended_at": now(),
            "items": { "data": [ { "current_period_end": now() } ] }
        }}
    });
    apply_event(&server, &deleted).await.unwrap();
    let left = server.store.wallet(id).await.unwrap().vip_until - now();
    assert!(left > 9 * 86_400, "{left}");
}

/// A renewal adds its month to whatever VIP there is: a week given by the
/// staff (or a month bought in the Store) isn't swallowed by it.
#[tokio::test]
async fn a_renewal_keeps_vip_from_elsewhere() {
    let (server, id) = setup().await;
    server.store.set_stripe_customer(id, "cus_9", true).await.unwrap();
    let month = 30 * 86_400;
    let start = now() - 86_400;
    let invoice = |n: &str, start: i64| {
        json!({
            "type": "invoice.paid",
            "data": { "object": {
                "id": n, "customer": "cus_9", "subscription": "sub_1",
                "amount_paid": 1490, "currency": "brl",
                "lines": { "data": [ { "period": { "start": start, "end": start + month } } ] }
            }}
        })
    };
    apply_event(&server, &invoice("in_a", start)).await.unwrap();
    let first = server.store.wallet(id).await.unwrap().vip_until;
    assert!(first >= start + month, "{first}");
    server.store.add_vip(id, now(), 7 * 86_400).await.unwrap();
    apply_event(&server, &invoice("in_b", start + month)).await.unwrap();
    apply_event(&server, &invoice("in_b", start + month)).await.unwrap(); // delivered twice
    let after = server.store.wallet(id).await.unwrap().vip_until;
    assert_eq!(after, first + 7 * 86_400 + month, "the week stays, the month is added once");
}

/// Who becomes VIP is told to the lounge ("alice is now VIP!", once, even
/// when the invoice comes twice); a month renewed isn't news.
#[tokio::test]
async fn a_new_vip_is_told_in_the_lounge() {
    let (server, id) = setup().await;
    server.store.set_stripe_customer(id, "cus_9", true).await.unwrap();
    let month = 30 * 86_400;
    let start = now();
    let invoice = |n: &str, start: i64| {
        json!({
            "type": "invoice.paid",
            "data": { "object": {
                "id": n, "customer": "cus_9", "subscription": "sub_1",
                "amount_paid": 1490, "currency": "brl",
                "lines": { "data": [ { "period": { "start": start, "end": start + month } } ] }
            }}
        })
    };
    let told = |server: &Server| {
        server.with(|l| l.staff_chat()).iter().filter(|l| l["text"] == "alice is now VIP!").count()
    };
    apply_event(&server, &invoice("in_a", start)).await.unwrap();
    apply_event(&server, &invoice("in_a", start)).await.unwrap(); // delivered twice
    assert_eq!(told(&server), 1);
    apply_event(&server, &invoice("in_b", start + month)).await.unwrap();
    assert_eq!(told(&server), 1, "a renewal is not told");
}

#[tokio::test]
async fn invoices_in_the_newer_api_find_the_player() {
    let (server, id) = setup().await;
    // No customer linked yet: the player comes from the subscription metadata.
    let invoice = json!({
        "type": "invoice.paid",
        "data": { "object": {
            "id": "in_2", "customer": "cus_new", "amount_paid": 1490, "currency": "brl",
            "parent": { "subscription_details": { "metadata": { "user_id": id.to_string() } } },
            "lines": { "data": [ { "period": { "end": now() + 86_400 } } ] }
        }}
    });
    apply_event(&server, &invoice).await.unwrap();
    assert!(server.store.wallet(id).await.unwrap().vip_until > now());
}

#[tokio::test]
async fn unknown_players_and_events_are_ignored() {
    let (server, _) = setup().await;
    apply_event(&server, &checkout(999, "paid", "checkout.session.completed")).await.unwrap();
    apply_event(&server, &json!({ "type": "ping", "data": { "object": {} } })).await.unwrap();
    assert!(apply_event(&server, &json!({ "type": "x" })).await.is_err(), "no object");
}

/// A refunded VIP month is found by its invoice (the charge names the
/// payment too, which is not how VIP months are recorded).
#[tokio::test]
async fn refunded_vip_months_end_vip_and_take_the_coins_back() {
    let (server, id) = setup().await;
    server.store.set_stripe_customer(id, "cus_9", true).await.unwrap();
    let invoice = json!({
        "type": "invoice.paid",
        "data": { "object": {
            "id": "in_5", "customer": "cus_9", "subscription": "sub_1", "amount_paid": 1490, "currency": "brl",
            "lines": { "data": [ { "period": { "end": now() + 30 * 86_400 } } ] }
        }}
    });
    apply_event(&server, &invoice).await.unwrap();
    // Part of the money back: the month stands.
    let partial = json!({
        "type": "charge.refunded",
        "data": { "object": { "payment_intent": "pi_55", "invoice": "in_5", "refunded": false } }
    });
    apply_event(&server, &partial).await.unwrap();
    assert!(server.store.wallet(id).await.unwrap().vip_until > now());
    let refund = json!({
        "type": "charge.refunded",
        "data": { "object": { "payment_intent": "pi_55", "invoice": "in_5", "refunded": true } }
    });
    apply_event(&server, &refund).await.unwrap();
    apply_event(&server, &refund).await.unwrap();
    let w = server.store.wallet(id).await.unwrap();
    assert!(w.vip_until <= now(), "VIP ends with the refund");
    assert_eq!(w.coins, 0, "the month's coins go back, once");
    // The same invoice delivered again later changes nothing.
    apply_event(&server, &invoice).await.unwrap();
    let w = server.store.wallet(id).await.unwrap();
    assert!(w.vip_until <= now());
    assert_eq!(w.coins, 0);
}

/// The first invoice of a subscription can arrive before the checkout that
/// links the customer to the player: the month must not be lost, nor paid twice.
#[tokio::test]
async fn a_new_subscription_is_granted_whatever_the_order_of_events() {
    let (server, id) = setup().await;
    let invoice = json!({
        "type": "invoice.paid",
        "data": { "object": {
            "id": "in_8", "customer": "cus_new", "subscription": "sub_8", "amount_paid": 1490, "currency": "brl",
            "lines": { "data": [ { "period": { "end": now() + 30 * 86_400 } } ] }
        }}
    });
    apply_event(&server, &invoice).await.unwrap();
    assert_eq!(server.store.wallet(id).await.unwrap().vip_until, 0, "nobody to give it to yet");
    let session = json!({
        "type": "checkout.session.completed",
        "data": { "object": {
            "id": "cs_8", "mode": "subscription", "payment_status": "paid",
            "client_reference_id": id.to_string(), "customer": "cus_new",
            "invoice": "in_8", "amount_total": 1490, "currency": "brl"
        }}
    });
    apply_event(&server, &session).await.unwrap();
    apply_event(&server, &invoice).await.unwrap();
    apply_event(&server, &session).await.unwrap();
    let w = server.store.wallet(id).await.unwrap();
    assert!(w.vip_until > now() + 29 * 86_400);
    assert_eq!(w.coins, VIP_MONTHLY_COINS as i64, "one month of coins");
    // The subscription's own metadata on the invoice is enough, too.
    let renewal = json!({
        "type": "invoice.paid",
        "data": { "object": {
            "id": "in_9", "customer": "cus_other", "amount_paid": 1490, "currency": "brl",
            "parent": { "subscription_details": { "metadata": { "user_id": id.to_string() } } },
            "lines": { "data": [ { "period": { "end": now() + 60 * 86_400 } } ] }
        }}
    });
    apply_event(&server, &renewal).await.unwrap();
    let w = server.store.wallet(id).await.unwrap();
    assert!(w.vip_until > now() + 59 * 86_400);
    assert_eq!(w.coins, 2 * VIP_MONTHLY_COINS as i64);
}

#[tokio::test]
async fn a_vip_month_given_to_a_friend_is_theirs_once_and_taken_back_on_refund() {
    let (server, giver) = setup().await;
    let friend = server
        .store
        .create_user(&NewUser {
            username: "bob",
            password_hash: "h",
            country: "BR",
            rating: 1200,
            role: Role::Player,
            ip: "1.2.3.5",
            minor: None,
        })
        .await
        .unwrap()
        .unwrap()
        .id;
    let paid_at = now();
    let gift = json!({
        "type": "checkout.session.completed",
        "data": { "object": {
            "id": "cs_2", "mode": "payment", "payment_status": "paid", "created": paid_at,
            "client_reference_id": giver.to_string(), "customer": "cus_9",
            "payment_intent": "pi_gift", "amount_total": 1490, "currency": "brl",
            "metadata": { "user_id": giver.to_string(), "gift_vip_to": friend.to_string() }
        }}
    });
    apply_event(&server, &gift).await.unwrap();
    apply_event(&server, &gift).await.unwrap(); // delivered twice
    let month = snook_legend_proto::shop::VIP_GIFT_SECS;
    let w = server.store.wallet(friend).await.unwrap();
    // (From the payment, as the server's clock had it.)
    assert!((0..=5).contains(&(w.vip_until - paid_at - month)), "one month, once");
    assert_eq!(w.coins, VIP_MONTHLY_COINS as i64);
    let mine = server.store.wallet(giver).await.unwrap();
    assert_eq!((mine.coins, mine.vip_until), (0, 0), "the giver gets nothing");
    assert_eq!(mine.stripe_customer.as_deref(), Some("cus_9"));
    let refund =
        json!({ "type": "charge.refunded", "data": { "object": { "payment_intent": "pi_gift" } } });
    apply_event(&server, &refund).await.unwrap();
    let w = server.store.wallet(friend).await.unwrap();
    assert!(w.vip_until <= now());
    assert_eq!(w.coins, 0);
    // A late delivery doesn't bring a refunded month back.
    apply_event(&server, &gift).await.unwrap();
    assert!(server.store.wallet(friend).await.unwrap().vip_until <= now());
}

#[tokio::test]
async fn the_welcome_pack_brings_its_items_and_coins_once() {
    use snook_legend_proto::shop::{WELCOME_COINS, WELCOME_ITEMS, has_welcome_pack};
    let (server, id) = setup().await;
    let mut paid = checkout(id, "paid", "checkout.session.completed");
    paid["data"]["object"]["metadata"]["pack"] = json!("welcome_pack");
    paid["data"]["object"]["payment_intent"] = json!("pi_welcome");
    apply_event(&server, &paid).await.unwrap();
    apply_event(&server, &paid).await.unwrap(); // delivered twice
    let w = server.store.wallet(id).await.unwrap();
    assert_eq!(w.coins, WELCOME_COINS as i64, "once");
    assert!(WELCOME_ITEMS.iter().all(|c| w.owned.iter().any(|o| o == c)));
    assert!(has_welcome_pack(&w.owned));
    let cue = w.equipped.get("cue").map(String::as_str);
    assert_eq!(cue, Some(WELCOME_ITEMS[0]), "the new cue is in use");
    let refund = json!({ "type": "charge.refunded", "data": { "object": { "payment_intent": "pi_welcome" } } });
    apply_event(&server, &refund).await.unwrap();
    assert_eq!(server.store.wallet(id).await.unwrap().coins, 0);
}

#[tokio::test]
async fn test_mode_payments_are_marked_and_left_out_of_the_revenue() {
    let (server, id) = setup().await;
    let mut paid = checkout(id, "paid", "checkout.session.completed");
    paid["livemode"] = json!(false);
    apply_event(&server, &paid).await.unwrap();
    let p = server.store.payment("pi_7").await.unwrap().unwrap();
    assert!(p.test, "made with the test keys");
    let revenue = server.store.metrics(now()).await.unwrap().revenue;
    assert!(revenue.is_empty(), "{revenue:?}");
    // Marked as real money by hand: it counts.
    server.store.set_payment_test("pi_7", false).await.unwrap();
    assert_eq!(server.store.metrics(now()).await.unwrap().revenue.len(), 1);
}

/// A payment that is not this server's (a pack it doesn't sell) is
/// answered, not refused again and again; a refunded welcome pack takes
/// its items back with its coins.
#[tokio::test]
async fn unknown_packs_are_answered_and_a_refunded_welcome_pack_goes_back() {
    use snook_legend_proto::shop::{WELCOME_ITEMS, WELCOME_PACK};
    let (server, id) = setup().await;
    let mut other = checkout(id, "paid", "checkout.session.completed");
    other["data"]["object"]["metadata"]["pack"] = json!("someone_elses");
    apply_event(&server, &other).await.unwrap();
    assert_eq!(server.store.wallet(id).await.unwrap().coins, 0);

    let mut welcome = checkout(id, "paid", "checkout.session.completed");
    welcome["data"]["object"]["metadata"]["pack"] = json!(WELCOME_PACK);
    welcome["data"]["object"]["payment_intent"] = json!("pi_welcome");
    apply_event(&server, &welcome).await.unwrap();
    let owned = server.store.wallet(id).await.unwrap().owned;
    assert!(WELCOME_ITEMS.iter().all(|i| owned.iter().any(|o| o == i)), "{owned:?}");
    let refund = json!({ "type": "charge.refunded", "data": { "object": { "payment_intent": "pi_welcome" } } });
    apply_event(&server, &refund).await.unwrap();
    let w = server.store.wallet(id).await.unwrap();
    assert!(WELCOME_ITEMS.iter().all(|i| !w.owned.iter().any(|o| o == i)), "{:?}", w.owned);
    assert_eq!(w.coins, 0);
}

/// Coins bought, turned into presents for a friend and then disputed: the
/// presents go back, newest first, as far as the buyer owes coins, and
/// what each cost comes off the debt (never past zero). Coins the buyer had
/// anyway keep their presents. Running the event again changes nothing.
#[tokio::test]
async fn presents_paid_with_refunded_coins_go_back() {
    use snook_legend_proto::shop::{ITEMS, bound};
    let (server, alice) = setup().await;
    let bob = server
        .store
        .create_user(&NewUser {
            username: "bob",
            password_hash: "h",
            country: "BR",
            rating: 1200,
            role: Role::Player,
            ip: "1.2.3.6",
            minor: None,
        })
        .await
        .unwrap()
        .unwrap()
        .id;
    // Two items any player can give, cheap enough for the pack.
    let mut giftable: Vec<_> =
        ITEMS.iter().filter(|i| !bound(i)).filter_map(|i| Some((i.coins()?, i.code))).collect();
    giftable.sort();
    let [(p1, c1), (p2, c2)] = [giftable[0], giftable[1]];
    assert!((p1 + p2) as i64 <= 1300);
    apply_event(&server, &checkout(alice, "paid", "checkout.session.completed")).await.unwrap();
    assert_eq!(server.store.wallet(alice).await.unwrap().coins, 1300);
    let t = now();
    server.store.gift_item(alice, bob, c1, p1 as i64, t).await.unwrap();
    server.store.gift_item(alice, bob, c2, p2 as i64, t + 1).await.unwrap();
    let owned = |w: &snook_legend_server::store::Wallet, c: &str| w.owned.iter().any(|o| o == c);
    let w = server.store.wallet(bob).await.unwrap();
    assert!(owned(&w, c1) && owned(&w, c2));
    let dispute = json!({ "type": "charge.dispute.created", "data": { "object": { "payment_intent": "pi_7" } } });
    apply_event(&server, &dispute).await.unwrap();
    apply_event(&server, &dispute).await.unwrap(); // delivered twice
    let w = server.store.wallet(bob).await.unwrap();
    assert!(!owned(&w, c1) && !owned(&w, c2), "both presents went back");
    assert_eq!(server.store.wallet(alice).await.unwrap().coins, 0, "and nothing is owed");

    // Coins of her own: the present she gave stays with him.
    let (server, alice) = setup().await;
    let bob = server
        .store
        .create_user(&NewUser {
            username: "bob",
            password_hash: "h",
            country: "BR",
            rating: 1200,
            role: Role::Player,
            ip: "1.2.3.6",
            minor: None,
        })
        .await
        .unwrap()
        .unwrap()
        .id;
    server.store.credit(alice, 1000, "won", Some("won:1"), now()).await.unwrap();
    apply_event(&server, &checkout(alice, "paid", "checkout.session.completed")).await.unwrap();
    server.store.gift_item(alice, bob, c1, p1 as i64, now()).await.unwrap();
    apply_event(&server, &dispute).await.unwrap();
    assert!(owned(&server.store.wallet(bob).await.unwrap(), c1), "paid with her own coins");
    assert_eq!(server.store.wallet(alice).await.unwrap().coins, 1000 - p1 as i64);
}

/// A dispute the bank decides for us gives back what it took, once; a
/// refund made after that takes it again; one lost gives nothing.
#[tokio::test]
async fn a_dispute_won_gives_the_purchase_back() {
    let (server, id) = setup().await;
    let paid = checkout(id, "paid", "checkout.session.completed");
    apply_event(&server, &paid).await.unwrap();
    let event = |kind: &str, status: &str| json!({ "type": kind, "data": { "object": { "payment_intent": "pi_7", "status": status } } });
    let coins = async || server.store.wallet(id).await.unwrap().coins;
    // Won with nothing taken: nothing to give.
    apply_event(&server, &event("charge.dispute.closed", "won")).await.unwrap();
    assert_eq!(coins().await, 1300);
    let dispute = event("charge.dispute.created", "needs_response");
    apply_event(&server, &dispute).await.unwrap();
    assert_eq!(coins().await, 0);
    apply_event(&server, &event("charge.dispute.closed", "lost")).await.unwrap();
    assert_eq!(coins().await, 0);
    for _ in 0..2 {
        apply_event(&server, &event("charge.dispute.closed", "won")).await.unwrap();
    }
    assert_eq!(coins().await, 1300, "once");
    assert!(!server.store.payment("pi_7").await.unwrap().unwrap().refunded);
    apply_event(&server, &dispute).await.unwrap(); // delivered late
    assert_eq!(coins().await, 1300);
    for _ in 0..2 {
        apply_event(&server, &event("charge.refunded", "succeeded")).await.unwrap();
    }
    assert_eq!(coins().await, 0, "refunded after all");
    apply_event(&server, &event("charge.dispute.closed", "won")).await.unwrap();
    assert_eq!(coins().await, 0);
}

/// A VIP month in a dispute won comes back with the time it had left.
#[tokio::test]
async fn a_dispute_won_gives_the_vip_month_back() {
    let (server, id) = setup().await;
    let t = now();
    let invoice = json!({ "type": "invoice.paid", "data": { "object": {
        "id": "in_5", "customer": "cus_1", "subscription": "sub_1", "amount_paid": 1490,
        "currency": "brl", "subscription_details": { "metadata": { "user_id": id.to_string() } },
        "lines": { "data": [{ "period": { "start": t, "end": t + 30 * 86_400 } }] },
    } } });
    apply_event(&server, &invoice).await.unwrap();
    let before = server.store.wallet(id).await.unwrap();
    assert!(before.vip_until > t && before.coins > 0);
    let event = |kind: &str| json!({ "type": kind, "data": { "object": { "invoice": "in_5", "status": "won" } } });
    apply_event(&server, &event("charge.dispute.created")).await.unwrap();
    assert!(server.store.wallet(id).await.unwrap().vip_until <= now());
    apply_event(&server, &event("charge.dispute.closed")).await.unwrap();
    let after = server.store.wallet(id).await.unwrap();
    assert_eq!(after.coins, before.coins);
    assert!((after.vip_until - before.vip_until).abs() < 86_400 + 60, "{after:?} {before:?}");
}
