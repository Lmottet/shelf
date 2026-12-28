//! Error reports to Sentry (ADR 0015): every `error!` of our own code, a panic
//! included, becomes one event. There is one only when `SENTRY_DSN` is set.
//!
//! [`Reports`] is a `tracing` layer: an event takes its route, `request_id` and
//! User from the request's span, and its stack from where it was logged. A
//! panic is logged by whoever catches it, so the panic hook sends nothing: it
//! keeps the stack for the line that says what the panic said, on whichever
//! thread and however much later. That line is reported once, and a panic
//! logged again as it travels up is not.
//!
//! What leaves is an allow-list, `allowed`, applied to every event.
//! The SDK sends from its own thread: nothing here waits on Sentry, except
//! [`Reporter`] being dropped at shutdown.

use std::{
    borrow::Cow,
    collections::{HashMap, VecDeque, hash_map::Entry},
    fmt,
    net::{IpAddr, SocketAddr},
    panic,
    sync::{Arc, Mutex, MutexGuard, Once, PoisonError},
    time::Duration,
};

use sentry::{
    Client, ClientOptions, Transport, TransportFactory, TransportOptions,
    integrations::backtrace::current_stacktrace,
    protocol::{Event, Exception, Frame, Level, Stacktrace, Thread, User},
    transports::ReqwestHttpTransportOptions,
};
use tokio::time::Instant;
use tracing::{
    Subscriber,
    field::{Field, Visit},
    span,
};
use tracing_subscriber::{Layer, layer::Context, registry::LookupSpan};

use crate::{config::Config, middleware::panic_message};

pub use crate::middleware::logging_panic;

/// How long one event may take to send, so that shutting down is never held
/// by a Sentry that does not answer.
const SEND_TIMEOUT: Duration = Duration::from_secs(5);

/// The crates whose `error!` is reported: ours. A dependency's may quote
/// anything.
const OUR_CRATES: [&str; 2] = ["shelf_api", "server"];

/// How the SDK is set up, or `None` without a DSN: then nothing is started.
pub fn options(config: &Config) -> Option<ClientOptions> {
    let mut options = ClientOptions::new()
        .release(config.git_sha.clone())
        .environment("production");
    // Set here, so that the SDK never reads `SENTRY_DSN` by itself.
    options.dsn = Some(config.sentry_dsn.clone()?);
    options.transport = Some(Arc::new(Https));
    options.in_app_include = OUR_CRATES.to_vec();
    options.max_breadcrumbs = 0;
    options.before_send = Some(Arc::new(|event| Some(allowed(event))));
    Some(options)
}

/// Sends what is reported. Dropping it sends what is still pending, waiting a
/// few seconds at most.
pub struct Reporter(Arc<Client>);

impl Reporter {
    /// The client of `options`, and from now on the stack of every panic.
    pub fn start(options: ClientOptions) -> Self {
        install_panic_hook();
        Self(Arc::new(Client::from(sentry::apply_defaults(options))))
    }

    pub fn client(&self) -> Arc<Client> {
        self.0.clone()
    }
}

impl Drop for Reporter {
    fn drop(&mut self) {
        self.0.close(None);
    }
}

impl fmt::Debug for Reporter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reporter").finish_non_exhaustive()
    }
}

/// The SDK's HTTPS transport, with a timeout on each send.
struct Https;

impl TransportFactory for Https {
    fn create_transport_with_options(&self, options: TransportOptions) -> Arc<dyn Transport> {
        let builder = reqwest::Client::builder().timeout(SEND_TIMEOUT);
        let options = ReqwestHttpTransportOptions::from(options);
        let options = match builder.build() {
            Ok(client) => options.with_client(client),
            // Leaves the SDK's own client, which has no timeout. Printed, since
            // this runs before `tracing` is set up.
            Err(error) => {
                eprintln!("error reports are sent with no timeout: {error}");
                options
            }
        };
        Arc::new(options.build())
    }
}

/// What leaves: nothing that is not copied here.
fn allowed(event: Event<'static>) -> Event<'static> {
    let mut contexts = event.contexts;
    contexts.retain(|name, _| matches!(name.as_str(), "os" | "rust" | "device"));
    let mut tags = event.tags;
    tags.retain(|name, _| matches!(name.as_str(), "route" | "request_id" | "error_kind"));
    let exception: Vec<Exception> = event
        .exception
        .into_iter()
        .map(|exception| Exception {
            ty: exception.ty,
            value: exception.value.map(|value| scrub(&value)),
            mechanism: exception.mechanism,
            stacktrace: exception.stacktrace.map(frames_only),
            ..Exception::default()
        })
        .collect();
    let threads: Vec<Thread> = event
        .threads
        .into_iter()
        .map(|thread| Thread {
            stacktrace: thread.stacktrace.map(frames_only),
            ..Thread::default()
        })
        .collect();
    Event {
        event_id: event.event_id,
        timestamp: event.timestamp,
        level: event.level,
        platform: event.platform,
        sdk: event.sdk,
        release: event.release,
        environment: event.environment,
        fingerprint: event.fingerprint,
        exception: exception.into(),
        threads: threads.into(),
        tags,
        contexts,
        user: event.user.map(|user| User {
            id: user.id,
            ..User::default()
        }),
        ..Event::default()
    }
}

/// Where the code was, without what it held.
fn frames_only(stacktrace: Stacktrace) -> Stacktrace {
    let frames = stacktrace
        .frames
        .into_iter()
        .map(|frame| Frame {
            function: frame.function,
            module: frame.module,
            package: frame.package,
            filename: frame.filename,
            abs_path: frame.abs_path,
            lineno: frame.lineno,
            colno: frame.colno,
            in_app: frame.in_app,
            instruction_addr: frame.instruction_addr,
            ..Frame::default()
        })
        .collect();
    Stacktrace {
        frames,
        ..Stacktrace::default()
    }
}

/// `text` without what may be somebody's: whatever is quoted, and any address.
/// Quotes are not paired, since what is inside may hold quotes of its own:
/// everything from the first one to the last goes.
fn scrub(text: &str) -> String {
    const QUOTES: [char; 3] = ['"', '\'', '`'];
    let unquoted = match text.find(QUOTES) {
        None => Cow::Borrowed(text),
        Some(first) => {
            let last = text.rfind(QUOTES).filter(|last| *last > first);
            // Every quote is one byte long.
            let after = last.map_or("", |last| &text[last + 1..]);
            Cow::Owned(format!("{}?{after}", &text[..first]))
        }
    };
    // The apps split on `\s` and U+0085, which is this set.
    let is_space = |c: char| c.is_whitespace() || c == '\u{feff}';
    let mut scrubbed = String::with_capacity(unquoted.len());
    for piece in unquoted.split_inclusive(is_space) {
        let word = piece.trim_end_matches(is_space);
        // Not the leading colons of `::1`.
        let bare = word
            .trim_start_matches(['(', '<'])
            .trim_end_matches([')', ',', ';', ':', '.', '>']);
        let address = bare.contains('@')
            || bare.contains("://")
            || bare.parse::<IpAddr>().is_ok()
            || bare.parse::<SocketAddr>().is_ok();
        scrubbed.push_str(if address { "?" } else { word });
        scrubbed.push_str(&piece[word.len()..]);
    }
    scrubbed
}

/// Where a panic was, kept until it is logged.
struct Panicked {
    /// What it said, which the line logging it says too.
    said: String,
    stacktrace: Option<Stacktrace>,
    /// Without the line, which moves at every change.
    file: Option<String>,
}

/// The panics no line has reported yet, the oldest first. Whoever catches one
/// may log it on another thread, or after an `await`.
static PANICS: Mutex<VecDeque<Panicked>> = Mutex::new(VecDeque::new());

/// Enough for those waiting to be logged; a panic nobody logs is pushed out.
const KEPT_PANICS: usize = 32;

fn panics() -> MutexGuard<'static, VecDeque<Panicked>> {
    PANICS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The panic that said `said`, if no line has reported it.
fn take_panic(said: &str) -> Option<Panicked> {
    let mut panics = panics();
    let at = panics.iter().position(|panicked| panicked.said == said)?;
    panics.remove(at)
}

fn install_panic_hook() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let next = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let panicked = Panicked {
                said: panic_message(info.payload()).to_owned(),
                stacktrace: current_stacktrace().map(before_the_panic),
                file: info.location().map(|at| at.file().to_owned()),
            };
            let mut panics = panics();
            panics.push_back(panicked);
            if panics.len() > KEPT_PANICS {
                panics.pop_front();
            }
            drop(panics);
            next(info);
        }));
    });
}

fn function(frame: &Frame) -> &str {
    frame.function.as_deref().unwrap_or_default()
}

/// Whether the frame is the standard library's, under the names each platform
/// gives its panic and closure machinery.
fn is_machinery(frame: &Frame) -> bool {
    let name = function(frame).trim_start_matches('<');
    [
        "std::",
        "core::",
        "alloc::",
        "__rust",
        "rust_begin_unwind",
        "rust_panic",
    ]
    .iter()
    .any(|start| name.starts_with(start))
}

/// Drop the frames of the hook and of the panic machinery, which would top
/// every stack. Only from the top: tokio catches panics further out.
fn before_the_panic(mut stacktrace: Stacktrace) -> Stacktrace {
    let frames = &mut stacktrace.frames;
    let hook = frames
        .iter()
        .rposition(|frame| function(frame).contains("shelf_api::report::"));
    if let Some(hook) = hook {
        frames.truncate(hook);
    }
    while frames.last().is_some_and(is_machinery) {
        frames.pop();
    }
    stacktrace
}

/// The innermost function of ours on a panic's stack, which tells apart two
/// panics of one file without the line.
fn our_function(stacktrace: &Stacktrace) -> Option<String> {
    let is_ours = |name: &&str| {
        let name = name.trim_start_matches('<');
        OUR_CRATES.iter().any(|ours| {
            name.strip_prefix(ours)
                .is_some_and(|rest| rest.starts_with("::"))
        })
    };
    let mut names = stacktrace.frames.iter().rev().map(function);
    names.find(is_ours).map(str::to_owned)
}

/// Drop the frames of `tracing` and of this module.
fn before_the_log(mut stacktrace: Stacktrace) -> Stacktrace {
    const LOGGING: [&str; 4] = [
        "tracing_core",
        "tracing_subscriber",
        "shelf_api::report",
        "backtrace",
    ];
    while stacktrace.frames.last().is_some_and(|frame| {
        let name = function(frame);
        LOGGING.iter().any(|part| name.contains(part))
            || name.starts_with("tracing::")
            || is_machinery(frame)
    }) {
        stacktrace.frames.pop();
    }
    stacktrace
}

/// The fields read from the request's span and from an `error!`. Every other
/// one is left in the log.
#[derive(Default)]
struct Fields {
    message: Option<String>,
    error: Option<String>,
    error_kind: Option<String>,
    panic: Option<String>,
    request_id: Option<String>,
    method: Option<String>,
    route: Option<String>,
    user_id: Option<String>,
}

impl Fields {
    fn set(&mut self, field: &Field, value: impl FnOnce() -> String) {
        let slot = match field.name() {
            "message" => &mut self.message,
            "error" => &mut self.error,
            "error_kind" => &mut self.error_kind,
            "panic" => &mut self.panic,
            "request_id" => &mut self.request_id,
            "method" => &mut self.method,
            "route" => &mut self.route,
            "user_id" => &mut self.user_id,
            _ => return,
        };
        *slot = Some(value());
    }
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.set(field, || value.to_owned());
    }

    /// Numbers and `%` values come here too.
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.set(field, || format!("{value:?}"));
    }
}

/// How long after an event the same one, for the same User, is not sent again:
/// what is retried every few minutes would use up the month's quota.
const SENT_AGAIN_AFTER: Duration = Duration::from_hours(1);

/// An issue's fingerprint and the User it happened to.
type Key = (Vec<Cow<'static, str>>, Option<String>);

/// The layer that reports, to the client `client` answers. It holds back
/// repeats; the log has every line.
pub struct Reports<C> {
    client: C,
    /// When each event of the last hour was sent.
    sent: Mutex<HashMap<Key, Instant>>,
}

impl<C: Fn() -> Option<Arc<Client>>> Reports<C> {
    pub fn to(client: C) -> Self {
        Self {
            client,
            sent: Mutex::default(),
        }
    }

    /// Whether `event` was not sent in the last hour, noting that it is now.
    fn due(&self, event: &Event<'static>) -> bool {
        let key = (
            event.fingerprint.to_vec(),
            event.user.as_ref().and_then(|user| user.id.clone()),
        );
        let now = Instant::now();
        let mut sent = self.sent.lock().unwrap_or_else(PoisonError::into_inner);
        sent.retain(|_, at| now.duration_since(*at) < SENT_AGAIN_AFTER);
        match sent.entry(key) {
            Entry::Occupied(_) => false,
            Entry::Vacant(entry) => {
                entry.insert(now);
                true
            }
        }
    }
}

impl<C> fmt::Debug for Reports<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reports").finish_non_exhaustive()
    }
}

impl<S, C> Layer<S> for Reports<C>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    C: Fn() -> Option<Arc<Client>> + 'static,
{
    fn on_new_span(&self, attrs: &span::Attributes<'_>, id: &span::Id, ctx: Context<'_, S>) {
        if attrs.metadata().name() != "request" {
            return;
        }
        let mut fields = Fields::default();
        attrs.record(&mut fields);
        if let Some(span) = ctx.span(id) {
            span.extensions_mut().insert(fields);
        }
    }

    fn on_record(&self, id: &span::Id, values: &span::Record<'_>, ctx: Context<'_, S>) {
        if let Some(span) = ctx.span(id)
            && let Some(fields) = span.extensions_mut().get_mut::<Fields>()
        {
            values.record(fields);
        }
    }

    fn on_event(&self, event: &tracing::Event<'_>, ctx: Context<'_, S>) {
        let metadata = event.metadata();
        let ours = metadata.target().split("::").next();
        if *metadata.level() != tracing::Level::ERROR
            || !ours.is_some_and(|name| OUR_CRATES.contains(&name))
        {
            return;
        }
        let Some(client) = (self.client)() else {
            return;
        };
        let mut said = Fields::default();
        event.record(&mut said);
        // A panic with nothing kept of it was already reported.
        let panicked = if let Some(panic) = &said.panic {
            let Some(panicked) = take_panic(panic) else {
                return;
            };
            Some(panicked)
        } else {
            None
        };

        let mut request = Fields::default();
        for span in ctx.event_scope(event).into_iter().flatten() {
            if let Some(fields) = span.extensions().get::<Fields>() {
                request.request_id.clone_from(&fields.request_id);
                request.method.clone_from(&fields.method);
                request.route.clone_from(&fields.route);
                request.user_id.clone_from(&fields.user_id);
            }
        }

        let report = report_of(said, request, panicked);
        if self.due(&report) {
            client.capture_event(report, None);
        }
    }
}

/// The report of one `error!`: what it said, the request it was in and, for a
/// panic, what was kept of it.
fn report_of(said: Fields, request: Fields, panicked: Option<Panicked>) -> Event<'static> {
    let message = said.message.unwrap_or_default();
    let kind = said.error_kind.map(|kind| scrub(&kind));
    let file = panicked.as_ref().and_then(|panicked| panicked.file.clone());
    let thrown_in = panicked
        .as_ref()
        .and_then(|panicked| panicked.stacktrace.as_ref())
        .and_then(our_function);
    // The same template answers several methods, each its own handler.
    let route = request
        .method
        .zip(request.route)
        .map(|(method, route)| format!("{method} {route}"));
    // Only what stays the same from one occurrence to the next.
    let fingerprint: Vec<Cow<'static, str>> = [
        Some(message.clone()),
        Some(route.clone().unwrap_or_default()),
        Some(kind.clone().unwrap_or_default()),
        file,
        thrown_in,
    ]
    .into_iter()
    .flatten()
    .map(Cow::Owned)
    .collect();
    let level = if panicked.is_some() {
        Level::Fatal
    } else {
        Level::Error
    };
    let stacktrace = match panicked {
        Some(panicked) => panicked.stacktrace,
        None => current_stacktrace().map(before_the_log),
    };
    let tags = [
        ("request_id", request.request_id),
        ("route", route),
        ("error_kind", kind),
    ];
    Event {
        level,
        fingerprint: fingerprint.into(),
        exception: vec![Exception {
            ty: message,
            value: said.panic.or(said.error),
            stacktrace,
            ..Exception::default()
        }]
        .into(),
        tags: tags
            .into_iter()
            .filter_map(|(name, value)| Some((name.to_owned(), value?)))
            .collect(),
        // A push names whose it was, outside any request.
        user: request.user_id.or(said.user_id).map(|id| User {
            id: Some(id),
            ..User::default()
        }),
        ..Event::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Fields, Frame, Panicked, Stacktrace, before_the_panic, function, report_of, scrub,
    };

    /// As Linux names them, outermost first. Tests elsewhere see only the
    /// names of the platform they run on.
    #[test]
    fn a_panic_stack_ends_where_the_code_panicked() {
        let names = [
            "std::panicking::catch_unwind",
            "shelf_api::timer::supervise::{{closure}}",
            "shelf_api::stats::sum",
            "core::result::unwrap_failed",
            "core::panicking::panic_fmt",
            "__rustc::rust_begin_unwind",
            "std::sys::backtrace::__rust_end_short_backtrace",
            "std::panicking::rust_panic_with_hook",
            "<alloc::boxed::Box<F,A> as core::ops::function::Fn<Args>>::call",
            "shelf_api::report::install_panic_hook::{{closure}}::{{closure}}",
            "sentry_backtrace::current_stacktrace",
            "backtrace::capture::Backtrace::new",
        ];
        let frames = names
            .iter()
            .map(|name| Frame {
                function: Some((*name).to_owned()),
                ..Frame::default()
            })
            .collect();
        let trimmed = before_the_panic(Stacktrace {
            frames,
            ..Stacktrace::default()
        });
        let left: Vec<&str> = trimmed.frames.iter().map(function).collect();
        assert_eq!(left, names[..3]);
    }

    #[test]
    fn two_panics_of_one_file_are_two_issues() {
        let panicked_in = |name: &str| {
            let frame = |name: &str| Frame {
                function: Some(name.to_owned()),
                ..Frame::default()
            };
            let said = Fields {
                message: Some("a task panicked".to_owned()),
                ..Fields::default()
            };
            let panicked = Panicked {
                said: "kaboom".to_owned(),
                stacktrace: Some(Stacktrace {
                    frames: vec![
                        frame("shelf_api::timer::supervise::{{closure}}"),
                        frame(name),
                        frame("serde_json::from_str"),
                    ],
                    ..Stacktrace::default()
                }),
                file: Some("src/stats.rs".to_owned()),
            };
            report_of(said, Fields::default(), Some(panicked)).fingerprint
        };
        assert_eq!(
            panicked_in("shelf_api::stats::sum"),
            panicked_in("shelf_api::stats::sum")
        );
        assert_ne!(
            panicked_in("shelf_api::stats::sum"),
            panicked_in("<shelf_api::stats::Goal>::left")
        );
    }

    /// The apps scrub by the same rule: the examples are shared with them.
    #[test]
    fn what_may_be_somebodys_goes() {
        let examples: serde_json::Value = serde_json::from_str(include_str!(
            "../../../packages/shared/src/rule-examples.json"
        ))
        .expect("rule-examples.json parses");
        let examples = examples["scrubbedText"].as_array().expect("a list");
        for example in examples {
            let text = example["input"].as_str().expect("a text");
            assert_eq!(scrub(text), example["value"], "{text}");
        }
    }
}
