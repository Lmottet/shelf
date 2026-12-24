//! Push tokens: a mobile Session registers its phone's token, and the token
//! goes when the Session ends, or when Expo says the phone is gone. The latter
//! is driven as in production, a Meeting announced and the timer run, with Expo
//! answering as `fixtures/expo` (see its README).

use std::time::Duration;

use serde_json::{Value, json};
use shelf_api::auth::sessions::{self, Kind};
use shelf_api::timer;
use sqlx::PgPool;
use uuid::Uuid;
use wiremock::{
    Mock, MockServer, Request, Respond, ResponseTemplate,
    matchers::{method, path as at},
};

use crate::auth::count;
use crate::support::*;

const PHONE: &str = "ExponentPushToken[aaaaaaaaaaaaaaaaaaaaaa]";
const OTHER_PHONE: &str = "ExpoPushToken[bbbbbbbbbbbbbbbbbbbbbb]";

async fn register(app: &TestApp, bearer: &str, token: &str) -> (u16, Value) {
    let body = json!({ "token": token });
    let res = api_raw(app, "PUT", "/me/push-token", Some(bearer), Some(body)).await;
    let status = res.status().as_u16();
    if status == 204 {
        return (status, Value::Null);
    }
    (status, json_body(res).await)
}

async fn user_id(app: &TestApp, bearer: &str) -> Uuid {
    let (status, me) = api(app, "GET", "/me", Some(bearer), None).await;
    assert_eq!(status, 200);
    me["id"].as_str().unwrap().parse().unwrap()
}

/// What the push slices would send to, for these Users.
async fn read_tokens(app: &TestApp, users: &[Uuid]) -> Vec<String> {
    let ids: Vec<_> = users.iter().map(|&id| id.into()).collect();
    let mut tokens: Vec<String> = shelf_api::push::recipients(&app.state, &ids)
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.token)
        .collect();
    tokens.sort();
    tokens
}

/// The same, for the Users behind these bearer tokens.
async fn tokens_of(app: &TestApp, bearers: &[&str]) -> Vec<String> {
    let mut ids = Vec::new();
    for bearer in bearers {
        ids.push(user_id(app, bearer).await);
    }
    read_tokens(app, &ids).await
}

/// Another Session of the User behind `bearer`.
async fn another_session(app: &TestApp, bearer: &str, kind: Kind) -> String {
    let id = user_id(app, bearer).await;
    sessions::create(&app.state, id.into(), kind)
        .await
        .unwrap()
        .token
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_mobile_session_registers_its_token_and_replaces_it(pool: PgPool) {
    let u = users(pool).await;
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [PHONE]);
    // Every app start registers again.
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    assert_eq!(register(&u.app, &u.ann, OTHER_PHONE).await.0, 204);
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [OTHER_PHONE]);
    assert_eq!(count(&u.app, "push_tokens").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn registering_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let body = json!({ "token": PHONE });
    let res = api_raw(&app, "PUT", "/me/push-token", None, Some(body)).await;
    assert_eq!(res.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_web_session_cannot_register_nor_take_a_token(pool: PgPool) {
    let u = users(pool).await;
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    let web = another_session(&u.app, &u.bob, Kind::Web).await;
    let (status, problem) = register(&u.app, &web, PHONE).await;
    assert_eq!(status, 403, "{problem}");
    assert_eq!(problem["code"], "mobile_session_required");
    assert_eq!(tokens_of(&u.app, &[&u.ann, &u.bob]).await, [PHONE]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_expo_push_token_is_taken(pool: PgPool) {
    let u = users(pool).await;
    let longest = format!("ExpoPushToken[{}]", "a".repeat(255 - 15));
    assert_eq!(register(&u.app, &u.ann, &longest).await.0, 204);
    let too_long = format!("ExpoPushToken[{}]", "a".repeat(255 - 14));
    for bad in [
        "",
        "abc",
        "ExponentPushToken[]",
        "ExponentPushToken[abc",
        "PushToken[abc]",
        " ExponentPushToken[abc]",
        "ExponentPushToken[a b]",
        &too_long,
    ] {
        let (status, problem) = register(&u.app, &u.ann, bad).await;
        assert_eq!(status, 422, "{bad:?}: {problem}");
        assert_eq!(problem["code"], "validation");
        let detail = problem["detail"].as_str().unwrap();
        assert!(detail.contains("token"), "{bad:?}: {detail}");
    }
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [longest]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_token_moves_to_the_session_that_registers_it(pool: PgPool) {
    let u = users(pool).await;
    // The same User signs in again on the same phone.
    let again = another_session(&u.app, &u.ann, Kind::Mobile).await;
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    assert_eq!(register(&u.app, &again, PHONE).await.0, 204);
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [PHONE]);
    assert_eq!(count(&u.app, "push_tokens").await, 1);
    // Then someone else does.
    assert_eq!(register(&u.app, &u.bob, PHONE).await.0, 204);
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [""; 0]);
    assert_eq!(tokens_of(&u.app, &[&u.bob]).await, [PHONE]);
    assert_eq!(count(&u.app, "push_tokens").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_token_taken_while_registering_answers_409(pool: PgPool) {
    let u = users(pool).await;
    let bob = user_id(&u.app, &u.bob).await;
    let db = &u.app.db;
    // Bob's registration, not committed yet.
    let mut other = db.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO push_tokens (session_id, token, created_at, updated_at)
         SELECT id, $2, now(), now() FROM sessions WHERE user_id = $1",
    )
    .bind(bob)
    .bind(PHONE)
    .execute(&mut *other)
    .await
    .unwrap();
    let carry_on = async {
        let waiting = "SELECT count(*) FROM pg_stat_activity
                       WHERE datname = current_database() AND wait_event_type = 'Lock'";
        for tries in 0.. {
            let blocked: i64 = sqlx::query_scalar(waiting).fetch_one(db).await.unwrap();
            if blocked > 0 {
                break;
            }
            assert!(tries < 500, "the registration never waited");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        other.commit().await.unwrap();
    };
    let ((status, problem), ()) = tokio::join!(register(&u.app, &u.ann, PHONE), carry_on);
    assert_eq!(status, 409, "{problem}");
    assert_eq!(tokens_of(&u.app, &[&u.ann]).await, [""; 0]);
    assert_eq!(tokens_of(&u.app, &[&u.bob]).await, [PHONE]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn ending_a_session_removes_its_token(pool: PgPool) {
    let u = users(pool).await;
    assert_eq!(register(&u.app, &u.bob, "ExpoPushToken[bob]").await.0, 204);

    // Logout.
    let phone = another_session(&u.app, &u.ann, Kind::Mobile).await;
    assert_eq!(register(&u.app, &phone, PHONE).await.0, 204);
    let res = api_raw(&u.app, "POST", "/auth/logout", Some(&phone), None).await;
    assert_eq!(res.status(), 204);
    assert_eq!(count(&u.app, "push_tokens").await, 1);

    // Revoked from another Session.
    let phone = another_session(&u.app, &u.ann, Kind::Mobile).await;
    assert_eq!(register(&u.app, &phone, PHONE).await.0, 204);
    let (_, list) = api(&u.app, "GET", "/me/sessions", Some(&phone), None).await;
    let own = list.as_array().unwrap();
    let id = own.iter().find(|s| s["current"] == true).unwrap()["id"]
        .as_str()
        .unwrap();
    let path = format!("/me/sessions/{id}");
    let res = api_raw(&u.app, "DELETE", &path, Some(&u.ann), None).await;
    assert_eq!(res.status(), 204);
    assert_eq!(count(&u.app, "push_tokens").await, 1);

    // Logout everywhere.
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    let res = api_raw(&u.app, "POST", "/auth/logout-all", Some(&u.ann), None).await;
    assert_eq!(res.status(), 204);
    assert_eq!(count(&u.app, "push_tokens").await, 1);
    assert_eq!(tokens_of(&u.app, &[&u.bob]).await, ["ExpoPushToken[bob]"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_expired_sessions_token_is_no_recipient(pool: PgPool) {
    let u = users(pool).await;
    let ann = user_id(&u.app, &u.ann).await;
    let bob = user_id(&u.app, &u.bob).await;
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    assert_eq!(register(&u.app, &u.bob, OTHER_PHONE).await.0, 204);

    // Ann's phone stays unused; Bob's is used every 25 days.
    u.app.clock.advance(time::Duration::days(25));
    user_id(&u.app, &u.bob).await;
    assert_eq!(read_tokens(&u.app, &[ann, bob]).await, [OTHER_PHONE, PHONE]);
    u.app.clock.advance(time::Duration::days(10));
    assert_eq!(read_tokens(&u.app, &[ann, bob]).await, [OTHER_PHONE]);
    // Still there, waiting to be swept.
    assert_eq!(count(&u.app, "push_tokens").await, 2);

    // However used, a Session ends 180 days after sign-in.
    for _ in 0..7 {
        user_id(&u.app, &u.bob).await;
        u.app.clock.advance(time::Duration::days(24));
    }
    assert_eq!(read_tokens(&u.app, &[bob]).await, [""; 0]);
}

const SEND: &str = "/expo/--/api/v2/push/send";
const RECEIPTS: &str = "/expo/--/api/v2/push/getReceipts";
const GONE_TICKET: &str = include_str!("fixtures/expo/tickets_device_not_registered.json");
const GONE_RECEIPT: &str = include_str!("fixtures/expo/receipts_device_not_registered.json");
const OK_RECEIPTS: &str = include_str!("fixtures/expo/receipts_ok.json");

/// A ticket per message, chosen by the phone it goes to.
struct Tickets<F>(F);

impl<F: Fn(&str) -> Value + Send + Sync> Respond for Tickets<F> {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let messages: Vec<Value> = request.body_json().unwrap();
        let tickets: Vec<_> = messages
            .iter()
            .map(|m| (self.0)(m["to"].as_str().unwrap()))
            .collect();
        ResponseTemplate::new(200).set_body_json(json!({ "data": tickets }))
    }
}

/// The documentation's two tickets: a phone that is gone, and one accepted.
fn fixture_ticket(gone: bool) -> Value {
    let answer: Value = serde_json::from_str(GONE_TICKET).unwrap();
    answer["data"][usize::from(!gone)].clone()
}

/// An accepted ticket whose receipt id is the phone it went to.
fn accepted(to: &str) -> Value {
    json!({ "status": "ok", "id": to })
}

fn refused(code: &str, to: &str) -> Value {
    json!({
        "status": "error",
        "message": format!("\"{to}\" was refused"),
        "details": { "error": code },
    })
}

/// The fixture's receipt of one status, under the id of `to`.
fn receipt(fixture: &str) -> Value {
    let answer: Value = serde_json::from_str(fixture).unwrap();
    answer["data"]["XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX"].clone()
}

async fn answer(mock: &MockServer, route: &str, with: impl Respond + 'static) {
    Mock::given(method("POST"))
        .and(at(route))
        .respond_with(with)
        .mount(mock)
        .await;
}

fn receipts(data: &Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({ "data": data }))
}

/// What each request to `route` carried.
async fn bodies(mock: &MockServer, route: &str) -> Vec<Value> {
    mock.received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == route)
        .map(|r| r.body_json().unwrap())
        .collect()
}

/// The phones of each send, sorted.
async fn sends(mock: &MockServer) -> Vec<Vec<String>> {
    bodies(mock, SEND)
        .await
        .iter()
        .map(|messages| {
            let mut to: Vec<String> = messages
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["to"].as_str().unwrap().to_owned())
                .collect();
            to.sort();
            to
        })
        .collect()
}

/// The ids of each receipts request, sorted.
async fn asked(mock: &MockServer) -> Vec<Vec<String>> {
    bodies(mock, RECEIPTS)
        .await
        .iter()
        .map(|body| {
            let mut ids: Vec<String> = serde_json::from_value(body["ids"].clone()).unwrap();
            ids.sort();
            ids
        })
        .collect()
}

/// Ann and Bob with a phone each. The Admin, who announces, is told nothing.
async fn phones(pool: PgPool) -> Users {
    let u = users(pool).await;
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);
    assert_eq!(register(&u.app, &u.bob, OTHER_PHONE).await.0, 204);
    u
}

/// Announce a Meeting in two weeks and run what is due.
async fn announce(u: &Users) {
    let start = u.app.clock.now() + time::Duration::days(14);
    let start = start
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let body = json!({ "starts_at": start });
    let (status, _) = api(&u.app, "POST", "/meetings", Some(&u.admin), Some(body)).await;
    assert_eq!(status, 201);
    timer::run_due(&u.app.state).await;
}

async fn later(u: &Users, by: time::Duration) {
    u.app.clock.advance(by);
    timer::run_due(&u.app.state).await;
}

const MINUTE: time::Duration = time::Duration::MINUTE;

async fn claims(u: &Users) -> i64 {
    count(&u.app, "meeting_push_claims").await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_gone_ticket_forgets_that_phone(pool: PgPool) {
    let u = phones(pool).await;
    let tickets = Tickets(|to: &str| fixture_ticket(to == PHONE));
    answer(&u.app.mock, SEND, tickets).await;

    announce(&u).await;
    assert_eq!(tokens_of(&u.app, &[&u.ann, &u.bob]).await, [OTHER_PHONE]);
    assert_eq!(count(&u.app, "push_tokens").await, 1);

    announce(&u).await;
    assert_eq!(
        sends(&u.app.mock).await,
        [vec![OTHER_PHONE, PHONE], vec![OTHER_PHONE]]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_push_only_gone_phones_refused_is_not_retried(pool: PgPool) {
    let u = phones(pool).await;
    answer(&u.app.mock, SEND, Tickets(|_: &str| fixture_ticket(true))).await;

    announce(&u).await;
    assert_eq!(count(&u.app, "push_tokens").await, 0);
    assert_eq!(claims(&u).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_retry_after_refusals_leaves_the_gone_phone_out(pool: PgPool) {
    let u = phones(pool).await;
    let tickets = Tickets(|to: &str| {
        if to == PHONE {
            fixture_ticket(true)
        } else {
            refused("MessageRateExceeded", to)
        }
    });
    answer(&u.app.mock, SEND, tickets).await;

    announce(&u).await;
    assert_eq!(claims(&u).await, 0);
    timer::run_due(&u.app.state).await;
    assert_eq!(
        sends(&u.app.mock).await,
        [vec![OTHER_PHONE, PHONE], vec![OTHER_PHONE]]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_phone_that_cannot_be_forgotten_does_not_send_the_push_again(pool: PgPool) {
    let u = phones(pool).await;
    sqlx::raw_sql(
        "CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql
             AS $$ BEGIN RAISE EXCEPTION 'refused'; END $$;
         CREATE TRIGGER refuse BEFORE DELETE ON push_tokens
             FOR EACH ROW EXECUTE FUNCTION refuse();",
    )
    .execute(&u.pool)
    .await
    .unwrap();
    let tickets = Tickets(|to: &str| fixture_ticket(to == PHONE));
    answer(&u.app.mock, SEND, tickets).await;

    announce(&u).await;
    assert_eq!(claims(&u).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_gone_receipt_fetched_after_15_minutes_forgets_that_phone(pool: PgPool) {
    let u = phones(pool).await;
    answer(&u.app.mock, SEND, Tickets(accepted)).await;
    let data = json!({ PHONE: receipt(GONE_RECEIPT), OTHER_PHONE: receipt(OK_RECEIPTS) });
    answer(&u.app.mock, RECEIPTS, receipts(&data)).await;
    announce(&u).await;

    later(&u, 14 * MINUTE).await;
    assert_eq!(asked(&u.app.mock).await, Vec::<Vec<String>>::new());
    assert_eq!(count(&u.app, "push_tokens").await, 2);

    later(&u, MINUTE).await;
    assert_eq!(asked(&u.app.mock).await, [[OTHER_PHONE, PHONE]]);
    assert_eq!(tokens_of(&u.app, &[&u.ann, &u.bob]).await, [OTHER_PHONE]);
    let sent = u.app.mock.received_requests().await.unwrap();
    let fetch = sent.iter().find(|r| r.url.path() == RECEIPTS).unwrap();
    assert_eq!(fetch.headers["authorization"], "Bearer test-expo-token");

    later(&u, time::Duration::HOUR).await;
    assert_eq!(asked(&u.app.mock).await.len(), 1, "answered, so forgotten");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_receipt_not_there_yet_is_asked_for_again_for_a_day(pool: PgPool) {
    let u = phones(pool).await;
    answer(&u.app.mock, SEND, Tickets(accepted)).await;
    // First Expo is down, then it has one receipt of the two.
    Mock::given(at(RECEIPTS))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(1)
        .mount(&u.app.mock)
        .await;
    let data = json!({ OTHER_PHONE: receipt(OK_RECEIPTS) });
    answer(&u.app.mock, RECEIPTS, receipts(&data)).await;
    announce(&u).await;

    later(&u, 15 * MINUTE).await;
    later(&u, time::Duration::HOUR).await;
    later(&u, time::Duration::HOUR).await;
    later(&u, time::Duration::days(1)).await;
    let both = vec![OTHER_PHONE, PHONE];
    assert_eq!(
        asked(&u.app.mock).await,
        [both.clone(), both, vec![PHONE]],
        "cleared by Expo after a day"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_phone_registered_again_since_the_send_is_kept(pool: PgPool) {
    let u = phones(pool).await;
    answer(&u.app.mock, SEND, Tickets(accepted)).await;
    let data = json!({ PHONE: receipt(GONE_RECEIPT) });
    answer(&u.app.mock, RECEIPTS, receipts(&data)).await;
    announce(&u).await;
    assert_eq!(register(&u.app, &u.ann, PHONE).await.0, 204);

    later(&u, 15 * MINUTE).await;
    assert_eq!(asked(&u.app.mock).await.len(), 1);
    assert_eq!(count(&u.app, "push_tokens").await, 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn receipts_are_fetched_with_the_database_away(pool: PgPool) {
    let u = phones(pool).await;
    answer(&u.app.mock, SEND, Tickets(accepted)).await;
    answer(&u.app.mock, RECEIPTS, receipts(&json!({}))).await;
    announce(&u).await;

    u.app.clock.advance(15 * MINUTE);
    let mut state = u.app.state.clone();
    state.db = unreachable_pool();
    timer::run_due(&state).await;
    assert_eq!(asked(&u.app.mock).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn other_errors_are_logged_by_user_without_the_token(pool: PgPool) {
    let logs = crate::logs::capture();
    let u = phones(pool).await;
    let tickets = Tickets(|to: &str| {
        if to == PHONE {
            refused("MessageTooBig", to)
        } else {
            accepted(to)
        }
    });
    answer(&u.app.mock, SEND, tickets).await;
    let mut failed = receipt(GONE_RECEIPT);
    failed["details"]["error"] = json!("InvalidCredentials");
    answer(
        &u.app.mock,
        RECEIPTS,
        receipts(&json!({ OTHER_PHONE: failed })),
    )
    .await;

    announce(&u).await;
    later(&u, 15 * MINUTE).await;

    let logs = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
    for (bearer, code) in [(&u.ann, "MessageTooBig"), (&u.bob, "InvalidCredentials")] {
        let user = user_id(&u.app, bearer).await.to_string();
        assert!(
            logs.lines()
                .any(|line| line.contains(&user) && line.contains(code)),
            "{code} of {user}: {logs}"
        );
    }
    assert!(!logs.contains("PushToken["), "{logs}");
    assert_eq!(count(&u.app, "push_tokens").await, 2);
}
