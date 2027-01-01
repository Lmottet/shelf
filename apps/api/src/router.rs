use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    extract::State,
    http::{HeaderName, Method, header},
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use serde::Serialize;
use tokio::sync::Semaphore;
use tower_http::{
    catch_panic::CatchPanicLayer,
    cors::{AllowOrigin, CorsLayer},
    limit::RequestBodyLimitLayer,
    timeout::TimeoutLayer,
};
use utoipa::{OpenApi, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    access::{self, Policies, Policy, Routes},
    auth,
    auth::Public,
    authors, blog, clubs, discord, editions,
    error::ApiError,
    extract::Json,
    holders, invitations, items, libraries, loans, lockout, lookup, meetings, middleware,
    openapi::ApiDoc,
    progress, push, quotes, reading_now, readings, series, sittings,
    state::AppState,
    stats, tags, users,
};

#[derive(Serialize, ToSchema)]
struct Health {
    status: &'static str,
    sha: String,
}

/// Liveness probe.
///
/// DB-free: never touches Postgres. Reports the commit SHA this build was made from.
#[utoipa::path(
    get,
    path = "/healthz",
    tag = "ops",
    responses((status = 200, description = "The API is up", body = Health))
)]
async fn healthz(_: Public, State(state): State<AppState>) -> Json<Health> {
    Json(Health {
        status: "ok",
        sha: state.config.git_sha.clone(),
    })
}

async fn fallback() -> ApiError {
    ApiError::NotFound
}

/// Request limits applied to every route.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_body_bytes: usize,
    pub timeout: Duration,
    pub max_concurrency: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_body_bytes: 1024 * 1024,
            timeout: Duration::from_secs(15),
            max_concurrency: 64,
        }
    }
}

/// Wrap routes in the shared layers. Later `.layer` calls are outer.
pub fn apply_middleware(
    router: Router<AppState>,
    policies: Policies,
    limits: Limits,
    state: AppState,
) -> Router {
    router
        .layer(from_fn_with_state(state.clone(), access::enforce))
        .layer(from_fn_with_state(state.clone(), middleware::csrf_origin))
        .layer(from_fn_with_state(state.clone(), middleware::rate_limit))
        .layer(RequestBodyLimitLayer::new(limits.max_body_bytes))
        // One semaphore shared by every route (tower's ConcurrencyLimitLayer
        // would create one per route when applied through `Router::layer`).
        .layer(from_fn_with_state(
            Arc::new(Semaphore::new(limits.max_concurrency)),
            middleware::limit_concurrency,
        ))
        .layer(from_fn_with_state(policies, access::find_policy))
        .layer(TimeoutLayer::with_status_code(
            // 503, not 408: 408 says the client was slow, and clients may resend it.
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            limits.timeout,
        ))
        .layer(CatchPanicLayer::custom(middleware::panic_response))
        .layer(from_fn(middleware::log_requests))
        .layer(from_fn(middleware::problem_json))
        .layer(from_fn(middleware::request_id))
        .layer(from_fn(middleware::security_headers))
        .layer(cors(&state))
        .with_state(state)
}

/// CORS for the web origin only, with credentials.
fn cors(state: &AppState) -> CorsLayer {
    let origin = state.config.web_origin.origin().ascii_serialization();
    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |o, _| {
            o.as_bytes() == origin.as_bytes()
        }))
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
        .expose_headers([HeaderName::from_static("x-request-id"), header::RETRY_AFTER])
        .max_age(Duration::from_secs(600))
}

/// Every route, with the policy it is served under.
#[allow(clippy::too_many_lines, reason = "a flat list, one line per route")]
pub(crate) fn routes() -> Routes {
    let anyone = OpenApiRouter::new()
        .routes(routes!(healthz))
        .routes(routes!(discord::health::bot_health));

    let app_sign_in = OpenApiRouter::new().routes(routes!(auth::routes::google_mobile));

    let sign_out = OpenApiRouter::new()
        .routes(routes!(auth::sessions::logout))
        .routes(routes!(auth::sessions::logout_all));

    let signed_in = OpenApiRouter::new()
        .routes(routes!(users::me, users::update_me))
        .routes(routes!(users::list_names))
        .routes(routes!(discord::links::preview))
        .routes(routes!(discord::links::confirm))
        .routes(routes!(discord::links::cancel))
        .routes(routes!(discord::links::get_own, discord::links::delete_own))
        .routes(routes!(auth::sessions::list_sessions))
        .routes(routes!(auth::sessions::revoke_session))
        .routes(routes!(push::register_push_token))
        .routes(routes!(libraries::get_own))
        .routes(routes!(libraries::directory))
        .routes(routes!(reading_now::list))
        .routes(routes!(items::view))
        .routes(routes!(stats::library::get_own))
        .routes(routes!(stats::library::get_of_library))
        .routes(routes!(stats::finished::list_own))
        .routes(routes!(stats::finished::list_of_library))
        .routes(routes!(items::add, items::list_own))
        .routes(routes!(items::update, items::remove))
        .routes(routes!(loans::start_loan, loans::list_item_loans))
        .routes(routes!(loans::list_own_loans))
        .routes(routes!(loans::list_borrowed_loans))
        .routes(routes!(loans::update_loan, loans::delete_loan))
        .routes(routes!(loans::return_loan))
        .routes(routes!(loans::add_borrowed_item))
        .routes(routes!(readings::create_reading, readings::list_readings))
        .routes(routes!(readings::update_reading, readings::remove_reading))
        .routes(routes!(progress::list, progress::create))
        .routes(routes!(loans::list_library_item_loans))
        .routes(routes!(progress::update, progress::remove))
        .routes(routes!(sittings::running))
        .routes(routes!(sittings::start))
        .routes(routes!(sittings::list, sittings::add))
        .routes(routes!(sittings::update, sittings::remove))
        .routes(routes!(sittings::stop))
        .routes(routes!(sittings::pause))
        .routes(routes!(sittings::resume))
        .routes(routes!(stats::goals::set, stats::goals::remove))
        .routes(routes!(quotes::list_item_quotes, quotes::add_quote))
        .routes(routes!(quotes::update_quote, quotes::remove_quote))
        .routes(routes!(quotes::list_own_quotes))
        .routes(routes!(quotes::list_library_item_quotes))
        .routes(routes!(tags::list_tags))
        .routes(routes!(items::apply_tag, items::detach_tag))
        .routes(routes!(tags::suggestions::suggest_tag))
        .routes(routes!(tags::suggestions::list_own_suggestions))
        .routes(routes!(authors::search))
        .routes(routes!(authors::get))
        .routes(routes!(editions::manual::create_manual))
        .routes(routes!(
            editions::audible::get_by_asin,
            editions::audible::put_by_asin
        ))
        .routes(routes!(editions::search_editions))
        .routes(routes!(editions::get))
        .routes(routes!(editions::fill))
        .routes(routes!(holders::get))
        .routes(routes!(holders::search))
        .routes(routes!(meetings::list))
        .routes(routes!(meetings::get))
        .routes(routes!(meetings::answers::answer))
        .routes(routes!(meetings::write::create))
        .routes(routes!(meetings::write::update, meetings::write::delete))
        .routes(routes!(meetings::write::cancel))
        .routes(routes!(meetings::answers::set, meetings::answers::clear))
        .routes(routes!(clubs::list, clubs::create))
        .routes(routes!(clubs::get, clubs::rename, clubs::delete))
        .routes(routes!(clubs::invitations::invitable))
        .routes(routes!(clubs::invitations::create))
        .routes(routes!(clubs::invitations::cancel))
        .routes(routes!(clubs::invitations::list_own))
        .routes(routes!(clubs::invitations::accept))
        .routes(routes!(clubs::invitations::decline))
        .routes(routes!(clubs::people::remove))
        .routes(routes!(
            clubs::people::add_organiser,
            clubs::people::remove_organiser
        ))
        .routes(routes!(series::create, series::search))
        .routes(routes!(series::get, series::rename))
        .routes(routes!(series::set_membership, series::remove_membership))
        .routes(routes!(lookup::routes::lookup))
        .routes(routes!(lookup::routes::confirm))
        .routes(routes!(lookup::routes::find_cover))
        .routes(routes!(stats::badges::get_own))
        .routes(routes!(stats::badges::get_of_library));

    let public = OpenApiRouter::new()
        .routes(routes!(blog::public::list))
        .routes(routes!(blog::public::get));

    // A path may serve callers of both kinds (GET /editions/{id} is any
    // User's, PATCH is an Admin's): each operation sits in its own group.
    let admin = OpenApiRouter::new()
        .routes(routes!(clubs::admin::list))
        .routes(routes!(clubs::admin::grant, clubs::admin::revoke))
        .routes(routes!(authors::rename, authors::delete))
        .routes(routes!(authors::merge))
        .routes(routes!(authors::lookalikes))
        .routes(routes!(series::lookalikes))
        .routes(routes!(blog::admin::list, blog::admin::create))
        .routes(routes!(
            blog::admin::get,
            blog::admin::update,
            blog::admin::delete
        ))
        .routes(routes!(blog::images::sign))
        .routes(routes!(blog::images::confirm))
        .routes(routes!(blog::lifecycle::publish))
        .routes(routes!(blog::lifecycle::unpublish))
        .routes(routes!(blog::admin::set_references))
        .routes(routes!(series::delete))
        .routes(routes!(series::merge))
        .routes(routes!(editions::correct))
        .routes(routes!(invitations::create, invitations::list))
        .routes(routes!(invitations::revoke))
        .routes(routes!(lockout::disable, lockout::enable))
        .routes(routes!(lockout::change_email))
        .routes(routes!(discord::guilds::list))
        .routes(routes!(discord::guilds::update, discord::guilds::delete))
        .routes(routes!(discord::channels::list))
        .routes(routes!(discord::silence::end))
        .routes(routes!(discord::guilds::reset_next_song))
        .routes(routes!(
            discord::content::songs::list,
            discord::content::songs::create
        ))
        .routes(routes!(
            discord::content::songs::replace,
            discord::content::songs::delete
        ))
        .routes(routes!(
            discord::content::triggers::list,
            discord::content::triggers::create
        ))
        .routes(routes!(
            discord::content::triggers::replace,
            discord::content::triggers::delete
        ))
        .routes(routes!(
            discord::content::random_replies::list,
            discord::content::random_replies::create
        ))
        .routes(routes!(
            discord::content::random_replies::replace,
            discord::content::random_replies::delete
        ))
        .routes(routes!(
            discord::content::command_replies::list,
            discord::content::command_replies::create
        ))
        .routes(routes!(
            discord::content::command_replies::replace,
            discord::content::command_replies::delete
        ))
        .routes(routes!(
            discord::content::birthdays::list,
            discord::content::birthdays::create
        ))
        .routes(routes!(
            discord::content::birthdays::replace,
            discord::content::birthdays::delete
        ))
        .routes(routes!(users::list))
        .routes(routes!(users::remove))
        .routes(routes!(tags::create_tag))
        .routes(routes!(tags::update_tag, tags::delete_tag))
        .routes(routes!(tags::suggestions::list_pending_suggestions))
        .routes(routes!(tags::suggestions::accept_suggestion))
        .routes(routes!(tags::suggestions::reject_suggestion));

    Routes::new(ApiDoc::openapi())
        .group(Policy::PROBE, anyone)
        .group(Policy::PUBLIC, public)
        .group(Policy::APP_SIGN_IN, app_sign_in)
        .group(Policy::SIGN_OUT, sign_out)
        .group(Policy::SIGNED_IN, signed_in)
        .group(Policy::ADMIN, admin)
        // Browser navigations to and from Google, not calls a client makes.
        .undocumented(
            Policy::SIGN_IN,
            Method::GET,
            "/auth/google/start",
            get(auth::routes::google_start),
        )
        .undocumented(
            Policy::SIGN_IN,
            Method::GET,
            "/auth/google/callback",
            get(auth::routes::google_callback),
        )
}

pub fn build_router(state: AppState) -> Router {
    build_router_with(state, Limits::default())
}

/// [`build_router`] with other limits; tests use it to reach them quickly.
pub fn build_router_with(state: AppState, limits: Limits) -> Router {
    let (router, _doc, policies) = routes().into_parts();
    apply_middleware(router.fallback(fallback), policies, limits, state)
}
