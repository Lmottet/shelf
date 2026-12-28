import { ApiError } from './api-error';

// What the apps' error reports to Sentry share (ADR 0015): which failures are worth one, how the
// API's are grouped, and what is taken out of their text. No Sentry here: each app has its own SDK.

/** Codes under 500 that mean the app itself sent something wrong, not that the User was refused. */
const appMistakes = new Set(['bad_request', 'malformed_json', 'method_not_allowed', 'unsupported_media_type']);
/** 408: the API itself took too long over a request, which is not the app waiting for it to wake. */
const apiTimeout = 408;
/** 5xx the API answers on purpose: no database connection free, a book provider or the bot down. */
const expectedServerCodes = new Set(['unavailable', 'upstream', 'bot_disconnected']);
/** What the host answers, with no Problem body, while the API sleeps or restarts. */
const hostAway = new Set([401, 404, 429, 502, 503, 504]);

/** How browsers say that nothing came back, a page's own chunk included. */
const noNetwork =
  /^(Failed to fetch|NetworkError when attempting to fetch|Load failed|Network request failed|error loading dynamically imported module|Importing a module script failed)/;

/** Whether a failure is part of normal use (a refusal, something not found, no network) rather than a bug. */
export function isExpected(error: unknown): boolean {
  if (error instanceof ApiError) return isExpectedAnswer(error);
  if (!(error instanceof Error)) return false;
  return error.name === 'AbortError' || (error.name === 'TypeError' && noNetwork.test(error.message));
}

function isExpectedAnswer({ kind, status = 0, code = '', cause }: ApiError): boolean {
  // No answer (offline, a timeout while the API wakes), unless one came and could not be read.
  if (kind === 'network') return !(cause instanceof Error && cause.name === 'SyntaxError');
  if (kind === 'unexpected_response') return hostAway.has(status);
  if (status >= 500) return expectedServerCodes.has(code);
  return status !== apiTimeout && !appMistakes.has(code);
}

/**
 * What groups an API answer in Sentry: which operation failed and how. Its stack is the same
 * `unwrap` for every one of them. `undefined` for anything else, which keeps the default grouping.
 */
export function apiErrorFingerprint(error: unknown): string[] | undefined {
  return !(error instanceof ApiError) || error.status === undefined
    ? undefined
    : ['api', error.operation ?? 'unknown', String(error.status), error.code ?? 'no-problem'];
}

const quote = /["'`]/;

/**
 * `text` without what may be somebody's: whatever is quoted, any address, and any path with a query
 * or a fragment. The API's rule (`report.rs`), held to `rule-examples.json`. Quotes are not paired,
 * since what is inside may hold quotes of its own: everything from the first one to the last goes.
 */
export function scrubText(text: string): string {
  return (
    unquote(text)
      // Rust's `char::is_whitespace` and `\s` differ by these two, so both sides name them.
      .split(/((?:\s|\u{85})+)/u)
      .map((word) => (isAddress(word) ? '?' : word))
      .join('')
  );
}

function unquote(text: string): string {
  const first = text.search(quote);
  if (first === -1) return text;
  const last = Math.max(text.lastIndexOf('"'), text.lastIndexOf("'"), text.lastIndexOf('`'));
  const after = last > first ? text.slice(last + 1) : '';
  return `${text.slice(0, first)}?${after}`;
}

function isAddress(word: string): boolean {
  const bare = word.replace(/^[(<]+/, '').replace(/(?<![),;:.>])[),;:.>]+$/, '');
  if (bare.includes('@') || bare.includes('://')) return true;
  if (bare.startsWith('/') && /[?#]/.test(bare)) return true;
  return isIpv4(bare) || isIpv6(bare);
}

function isIpv4(text: string): boolean {
  const parts = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})(?::\d{1,5})?$/.exec(text);
  return parts?.slice(1).every((part) => Number(part) <= 255) ?? false;
}

function isIpv6(text: string): boolean {
  const address = /^\[(.*)\](?::\d{1,5})?$/.exec(text)?.[1] ?? text;
  // `::` stands for the zeros left out; a time of day has neither it nor eight groups.
  return /^[\da-f:.]+$/i.test(address) && (address.includes('::') || address.split(':').length === 8);
}

/** The parts of a Sentry event the apps read, whichever SDK made it. */
export interface ReportEvent {
  event_id?: string;
  timestamp?: number;
  level?: string;
  platform?: string;
  sdk?: unknown;
  release?: string;
  message?: string;
  dist?: string;
  environment?: string;
  fingerprint?: string[];
  exception?: {
    values?: {
      type?: string;
      value?: string;
      mechanism?: { type: string; handled?: boolean };
      stacktrace?: { frames?: ReportFrame[] };
    }[];
  };
  debug_meta?: { images?: { type: string; debug_id?: string | null; code_file?: string | null }[] };
}

interface ReportFrame {
  function?: string;
  module?: string;
  filename?: string;
  abs_path?: string;
  lineno?: number;
  colno?: number;
  in_app?: boolean;
  /** Set on a frame that is not JavaScript's, a Java one say. */
  platform?: string;
}

/**
 * What leaves of an event (ADR 0015): nothing that is not copied here. `null` for an expected
 * failure. `about` is what the app knows: who is signed in, and its own tags, the route among them.
 */
export function allowedEvent<E extends ReportEvent>(
  event: E,
  error: unknown,
  about: { userId?: string; tags: Record<string, string | undefined> },
): E | null {
  if (isExpected(error)) return null;
  const requestId = error instanceof ApiError ? error.requestId : undefined;
  const tags = Object.entries({ ...about.tags, request_id: requestId }).filter(([, value]) => value !== undefined);

  return {
    type: undefined,
    event_id: event.event_id,
    timestamp: event.timestamp,
    level: event.level,
    platform: event.platform,
    sdk: event.sdk,
    release: event.release,
    dist: event.dist,
    environment: event.environment,
    fingerprint: apiErrorFingerprint(error),
    message: safeMessage(error, event),
    exception: {
      values: event.exception?.values?.map(({ type, value, mechanism, stacktrace }) => ({
        ...safeText(error, type, value),
        mechanism: mechanism && { type: mechanism.type, handled: mechanism.handled },
        stacktrace: stacktrace && { frames: stacktrace.frames?.map((frame) => frameOnly(frame)) },
      })),
    },
    // What matches a minified stack to its source maps.
    debug_meta: {
      images: event.debug_meta?.images?.flatMap((image) =>
        image.type === 'sourcemap' ? [{ type: image.type, debug_id: image.debug_id, code_file: withoutQuery(image.code_file ?? undefined) }] : [],
      ),
    },
    tags: Object.fromEntries(tags),
    user: about.userId === undefined ? undefined : { id: about.userId },
  } as unknown as E;
}

/** The event's own message: a captured one, or all that an event without an exception says. */
function safeMessage(error: unknown, { message, level, exception }: ReportEvent): string | undefined {
  if (!message) return undefined;
  const hasException = (exception?.values?.length ?? 0) > 0;
  if (error === undefined || error instanceof Error) return hasException ? undefined : scrubText(message);
  // `captureMessage` hands its text in as the original exception, as a thrown string arrives: the
  // level tells them apart.
  if (typeof error === 'string' && level !== 'error' && level !== 'fatal') return scrubText(message);
  // A thrown string or object is its own message: nothing says what is in it.
  return hasException ? undefined : 'thrown value that is no Error';
}

/** The type and message of one error of the chain, without what may be somebody's. */
function safeText(error: unknown, type: string | undefined, value: string | undefined) {
  // A thrown string or object is its own message: nothing says what is in it.
  if (!(error instanceof Error)) return { type: 'Error', value: 'thrown value that is no Error' };
  // Its message goes on with the Problem's `detail`, which may quote what was typed.
  const safe = type === 'ApiError' ? value?.split(':', 1)[0] : value;
  return { type: type && scrubText(type), value: safe && scrubText(safe) };
}

/** Where the code was, without what it held. */
function frameOnly({ function: name, module, filename, abs_path, lineno, colno, in_app, platform }: ReportFrame): ReportFrame {
  return { function: name, module, filename: withoutQuery(filename), abs_path: withoutQuery(abs_path), lineno, colno, in_app, platform };
}

/** A frame of an inline script names the page, whose address may hold a token. */
function withoutQuery(url: string | undefined): string | undefined {
  return url?.split(/[?#]/, 1)[0];
}
