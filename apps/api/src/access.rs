//! Who may call a route and which protections it gets, declared where the
//! route is registered.
//!
//! [`Routes`] is the only way to register a route, and each registration names
//! a [`Policy`]. The middleware enforces that policy before the handler runs,
//! refuses a route that has none, and the same policy writes the cross-cutting
//! responses (401, 403, 429...) into the contract, so the two cannot drift.

use std::{collections::HashMap, sync::Arc};

use axum::{
    Router,
    extract::{MatchedPath, Request, State},
    http::{HeaderValue, Method, header},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::MethodRouter,
};
use utoipa::openapi::{
    OpenApi, Ref, RefOr, ResponseBuilder, content::ContentBuilder, path::Operation,
    security::SecurityRequirement,
};
use utoipa_axum::router::OpenApiRouter;

use crate::{
    auth::{self, Role},
    error::{ApiError, problem_for_status},
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Caller {
    Anyone,
    User,
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    caller: Caller,
    /// Counts against the global per-IP limit, and may queue for a slot.
    pub(crate) limited: bool,
    /// Also counts against the stricter per-IP limit on sign-in.
    pub(crate) auth_limited: bool,
    /// Unsafe methods need the web `Origin` unless a bearer token is sent.
    pub(crate) origin_checked: bool,
}

impl Policy {
    /// Open to anyone.
    pub const PUBLIC: Self = Self {
        caller: Caller::Anyone,
        limited: true,
        auth_limited: false,
        origin_checked: true,
    };
    /// Open, and answered even when the app is saturated.
    pub const PROBE: Self = Self {
        limited: false,
        ..Self::PUBLIC
    };
    /// The browser half of signing in.
    pub const SIGN_IN: Self = Self {
        auth_limited: true,
        ..Self::PUBLIC
    };
    /// A native app signing in. It has no Origin and no bearer token yet, but
    /// authenticates with the ID token itself and sets no cookie, so there is
    /// nothing to forge.
    pub const APP_SIGN_IN: Self = Self {
        origin_checked: false,
        ..Self::SIGN_IN
    };
    /// Any signed-in User.
    pub const SIGNED_IN: Self = Self {
        caller: Caller::User,
        ..Self::PUBLIC
    };
    /// Signing out: a signed-in User, under the sign-in limit.
    pub const SIGN_OUT: Self = Self {
        auth_limited: true,
        ..Self::SIGNED_IN
    };
    /// Admins only.
    pub const ADMIN: Self = Self {
        caller: Caller::Admin,
        ..Self::PUBLIC
    };

    /// Add what this policy can answer to an operation's documentation. A
    /// response the handler documents itself is left alone.
    fn document(self, method: &Method, op: &mut Operation) {
        let mut add = |status: &str, description: &str| {
            op.responses
                .responses
                .entry(status.to_string())
                .or_insert_with(|| problem(description));
        };
        let origin = self.origin_checked && !method.is_safe();
        match (self.caller, origin) {
            (Caller::Admin, true) => add(
                "403",
                "Not an Admin, or a cookie-authenticated call without the web Origin",
            ),
            (Caller::Admin, false) => add("403", "Not an Admin"),
            (_, true) => add("403", "A cookie-authenticated call without the web Origin"),
            (_, false) => {}
        }
        if self.caller != Caller::Anyone {
            add("401", "Not signed in");
            let no_scopes: [&str; 0] = [];
            op.security = Some(vec![
                SecurityRequirement::new("bearer", no_scopes),
                SecurityRequirement::new("cookie", no_scopes),
            ]);
        }
        if self.limited {
            add("429", "Too many requests from this IP; see Retry-After");
        }
        if op.request_body.is_some() {
            add("400", "The body is not valid JSON");
            add("413", "The body is too large");
            add("415", "The body is not sent as application/json");
            add("422", "The body does not fit the schema");
        } else if op.parameters.as_ref().is_some_and(|p| !p.is_empty()) {
            add("400", "A parameter could not be read");
        }
        add("500", "Unexpected failure");
        if self.limited {
            add(
                "503",
                "Too slow (`timeout`), or no database connection was free (`unavailable`, with Retry-After)",
            );
        }
    }
}

fn problem(description: &str) -> RefOr<utoipa::openapi::Response> {
    let content = ContentBuilder::new()
        .schema(Some(Ref::from_schema_name("Problem")))
        .build();
    ResponseBuilder::new()
        .description(description)
        .content("application/problem+json", content)
        .build()
        .into()
}

/// The declared routes: path, then method.
#[derive(Debug, Clone, Default)]
pub struct Policies(Arc<HashMap<String, HashMap<Method, Policy>>>);

/// Collects routes, each with its [`Policy`].
pub struct Routes {
    router: OpenApiRouter<AppState>,
    policies: HashMap<String, HashMap<Method, Policy>>,
}

impl std::fmt::Debug for Routes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Routes")
            .field("policies", &self.policies)
            .finish_non_exhaustive()
    }
}

impl Routes {
    pub fn new(doc: OpenApi) -> Self {
        Self {
            router: OpenApiRouter::with_openapi(doc),
            policies: HashMap::new(),
        }
    }

    /// Register documented routes that share `policy`.
    #[must_use]
    pub fn group(mut self, policy: Policy, mut group: OpenApiRouter<AppState>) -> Self {
        for (path, item) in &mut group.get_openapi_mut().paths.paths {
            for (method, op) in [
                (Method::GET, &mut item.get),
                (Method::POST, &mut item.post),
                (Method::PUT, &mut item.put),
                (Method::PATCH, &mut item.patch),
                (Method::DELETE, &mut item.delete),
            ] {
                if let Some(op) = op {
                    policy.document(&method, op);
                    declare(&mut self.policies, path, method, policy);
                }
            }
        }
        self.router = self.router.merge(group);
        self
    }

    /// Register a route that stays out of the contract.
    #[must_use]
    pub fn undocumented(
        mut self,
        policy: Policy,
        method: Method,
        path: &str,
        handler: MethodRouter<AppState>,
    ) -> Self {
        declare(&mut self.policies, path, method, policy);
        self.router = self.router.route(path, handler);
        self
    }

    pub fn into_parts(self) -> (Router<AppState>, OpenApi, Policies) {
        let (router, doc) = self.router.split_for_parts();
        (router, doc, Policies(Arc::new(self.policies)))
    }
}

fn declare(
    policies: &mut HashMap<String, HashMap<Method, Policy>>,
    path: &str,
    method: Method,
    policy: Policy,
) {
    policies
        .entry(path.to_string())
        .or_default()
        .insert(method, policy);
}

/// What was declared for a matched route; absent when no route matched.
#[derive(Debug, Clone)]
enum Declared {
    Policy(Policy),
    /// The path exists, but not with this method.
    OtherMethods(String),
    /// The route bypassed [`Routes`].
    Nothing,
}

/// The policy of the route this request matched, if it declared one.
pub(crate) fn policy_of(req: &Request) -> Option<Policy> {
    match req.extensions().get()? {
        Declared::Policy(policy) => Some(*policy),
        _ => None,
    }
}

/// Whether the matched route was registered under [`Policy::ADMIN`].
pub(crate) fn declared_admin(extensions: &axum::http::Extensions) -> bool {
    matches!(
        extensions.get(),
        Some(Declared::Policy(Policy {
            caller: Caller::Admin,
            ..
        }))
    )
}

/// Look the route's policy up once, for every layer inside this one.
pub(crate) async fn find_policy(
    State(policies): State<Policies>,
    mut req: Request,
    next: Next,
) -> Response {
    if let Some(path) = req.extensions().get::<MatchedPath>() {
        // axum answers HEAD with the GET handler.
        let method = match *req.method() {
            Method::HEAD => &Method::GET,
            ref other => other,
        };
        let declared = match policies.0.get(path.as_str()) {
            None => Declared::Nothing,
            Some(methods) => {
                if let Some(policy) = methods.get(method) {
                    Declared::Policy(*policy)
                } else {
                    let mut allow: Vec<&str> = methods.keys().map(Method::as_str).collect();
                    allow.sort_unstable();
                    Declared::OtherMethods(allow.join(","))
                }
            }
        };
        req.extensions_mut().insert(declared);
    }
    next.run(req).await
}

/// Attached to the 500 that answers a route registered without a policy.
#[derive(Clone, Copy, Debug)]
pub struct Undeclared;

/// Admit or refuse the caller. The handler only runs once its policy is met.
pub(crate) async fn enforce(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let policy = match req.extensions().get() {
        // No route matched: the fallback answers 404.
        None => return next.run(req).await,
        Some(Declared::Policy(policy)) => *policy,
        Some(Declared::OtherMethods(allow)) => {
            let mut res = problem_for_status(axum::http::StatusCode::METHOD_NOT_ALLOWED);
            if let Ok(allow) = HeaderValue::from_str(allow) {
                res.headers_mut().insert(header::ALLOW, allow);
            }
            return res;
        }
        Some(Declared::Nothing) => {
            let mut res = ApiError::from(anyhow::anyhow!("route registered without a policy"))
                .into_response();
            res.extensions_mut().insert(Undeclared);
            return res;
        }
    };
    if policy.caller != Caller::Anyone {
        let user = match auth::authenticate(&state, req.headers()).await {
            Ok(user) => user,
            Err(refusal) => return refusal.into_response(),
        };
        // The id and nothing else about them: every later line of this
        // request carries it (the span is `middleware::request_id`'s).
        tracing::Span::current().record("user_id", tracing::field::display(user.id));
        if policy.caller == Caller::Admin && user.role != Role::Admin {
            return ApiError::Forbidden.into_response();
        }
        req.extensions_mut().insert(user);
    }
    next.run(req).await
}
