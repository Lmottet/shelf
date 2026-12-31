//! The bot's side of a test: a Guild it has joined, its settings, and what
//! Discord received.

use serde_json::{Value, json};
use shelf_api::discord::handle_event;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

use super::{TestApp, Users, api};

/// Where a message to `channel` is posted.
pub(crate) fn messages_path(channel: &str) -> String {
    format!("/discord/api/v10/channels/{channel}/messages")
}

/// The captured event of the bot joining a Guild, as this one.
pub(crate) fn guild_create(id: &str, name: &str) -> String {
    let event = include_str!("../discord/events/guild_create.json");
    let mut event: Value = serde_json::from_str(event).expect("a captured event");
    event["d"]["id"] = id.into();
    event["d"]["name"] = name.into();
    event.to_string()
}

/// The Guilds as the Admin lists them.
pub(crate) async fn guilds(u: &Users) -> Vec<Value> {
    let (status, body) = api(&u.app, "GET", "/discord/guilds", Some(&u.admin), None).await;
    assert_eq!(status, 200, "{body}");
    body.as_array().unwrap().clone()
}

/// The bot joins this Guild; returns it as the Admin lists it.
pub(crate) async fn join_guild(u: &Users, discord_id: &str, name: &str) -> Value {
    handle_event(&u.app.state, guild_create(discord_id, name))
        .await
        .expect("handled");
    let guilds = guilds(u).await;
    let joined = guilds.into_iter().find(|g| g["discord_id"] == discord_id);
    joined.expect("listed")
}

/// An Admin's change to a Guild's settings, as answered.
pub(crate) async fn change_guild(u: &Users, guild: &Value, change: Value) -> (u16, Value) {
    let path = format!("/discord/guilds/{}", guild["id"].as_str().unwrap());
    api(&u.app, "PATCH", &path, Some(&u.admin), Some(change)).await
}

/// [`change_guild`], which must be accepted; returns the Guild.
pub(crate) async fn set_guild(u: &Users, guild: &Value, change: Value) -> Value {
    let (status, body) = change_guild(u, guild, change).await;
    assert_eq!(status, 200, "{body}");
    body
}

/// What Discord answers to a message it takes.
pub(crate) fn taken() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({}))
}

/// Discord answers this to what is posted in `channel`.
pub(crate) async fn answering(mock: &MockServer, channel: &str, answer: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(messages_path(channel)))
        .respond_with(answer)
        .mount(mock)
        .await;
}

/// The bodies posted to this path of Discord's API, oldest first.
pub(crate) async fn posted_to(app: &TestApp, path: &str) -> Vec<Value> {
    let requests = app.mock.received_requests().await.unwrap();
    requests
        .iter()
        .filter(|request| request.method.as_str() == "POST" && request.url.path() == path)
        .map(|request| request.body_json().unwrap())
        .collect()
}

/// Every message posted, as (channel, body), in order.
pub(crate) async fn all_posts(app: &TestApp) -> Vec<(String, Value)> {
    let requests = app.mock.received_requests().await.unwrap();
    requests
        .iter()
        .filter_map(|request| {
            let channel = request
                .url
                .path()
                .strip_prefix("/discord/api/v10/channels/")?
                .strip_suffix("/messages")?;
            Some((channel.to_owned(), request.body_json().unwrap()))
        })
        .collect()
}
