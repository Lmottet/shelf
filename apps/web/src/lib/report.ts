import type { QueryClient } from '@tanstack/react-query';
import type { AnyRouter } from '@tanstack/react-router';

import {
  captureException,
  dedupeIntegration,
  eventFiltersIntegration,
  globalHandlersIntegration,
  init,
  linkedErrorsIntegration,
  type BrowserOptions,
  type ErrorEvent,
  type EventHint,
  type StackFrame,
} from '@sentry/react';

import { ApiError, apiErrorFingerprint, isExpected, meKeys, scrubText } from '@shelf/shared';

// Error reports to Sentry (ADR 0015), in a production build with a DSN only. Everything that would
// be sent goes through `allowed`, whoever captured it: the query client, the router's error screen
// or a global handler. One error object is one event: the SDK skips one it has already captured.

/** The app being reported on: where it is, and who is signed in. */
let app: { router: AnyRouter; queryClient: QueryClient } | undefined;

export function reportsAbout(router: AnyRouter, queryClient: QueryClient): void {
  app = { router, queryClient };
}

/** Hands a failure to Sentry, if reporting is on: `allowed` decides whether it is worth sending. */
export function reportError(error: unknown): void {
  captureException(error);
}

export interface ReportingOptions {
  dsn: string;
  /** The commit this build was made from, as the API's `/healthz` names its own. */
  release?: string;
  /** Replaces the network, in tests. */
  transport?: BrowserOptions['transport'];
}

export function startReporting({ dsn, release, transport }: ReportingOptions): void {
  init({
    dsn,
    release,
    transport,
    environment: 'production',
    // Errors only: no breadcrumbs, sessions or tracing, and nothing the list does not name.
    defaultIntegrations: false,
    integrations: [globalHandlersIntegration(), linkedErrorsIntegration(), dedupeIntegration(), eventFiltersIntegration()],
    maxBreadcrumbs: 0,
    sendClientReports: false,
    dataCollection: {
      userInfo: false,
      cookies: false,
      httpHeaders: { request: false, response: false },
      httpBodies: [],
      urlQueryParams: false,
      graphQL: { document: false, variables: false },
      genAI: { inputs: false, outputs: false },
      mcp: { inputs: false, outputs: false },
      databaseQueryData: false,
      queues: false,
      stackFrameVariables: false,
      frameContextLines: 0,
    },
    beforeSend: allowed,
  });
}

/** What leaves: nothing that is not copied here. `null` for an expected failure. */
function allowed(event: ErrorEvent, { originalException: error }: EventHint): ErrorEvent | null {
  if (isExpected(error)) return null;
  const userId = app?.queryClient.getQueryData(meKeys.detail())?.id;
  const requestId = error instanceof ApiError ? error.requestId : undefined;
  const route = currentRoute();

  return {
    type: undefined,
    event_id: event.event_id,
    timestamp: event.timestamp,
    level: event.level,
    platform: event.platform,
    sdk: event.sdk,
    release: event.release,
    environment: event.environment,
    fingerprint: apiErrorFingerprint(error),
    exception: {
      values: event.exception?.values?.map(({ type, value, mechanism, stacktrace }) => ({
        ...safeText(error, type, value),
        mechanism: mechanism && { type: mechanism.type, handled: mechanism.handled },
        stacktrace: stacktrace && { frames: stacktrace.frames?.map(frameOnly) },
      })),
    },
    // What matches a minified stack to its source maps.
    debug_meta: {
      images: event.debug_meta?.images?.flatMap((image) =>
        image.type === 'sourcemap' ? [{ type: image.type, debug_id: image.debug_id, code_file: withoutQuery(image.code_file) }] : [],
      ),
    },
    tags: { ...(route !== undefined && { route }), ...(requestId !== undefined && { request_id: requestId }) },
    user: userId === undefined ? undefined : { id: userId },
  };
}

/** The type and message of one error of the chain, without what may be somebody's. */
function safeText(error: unknown, type: string | undefined, value: string | undefined) {
  // A thrown string or object is its own message: nothing says what is in it.
  if (!(error instanceof Error)) return { type: 'Error', value: 'thrown value that is no Error' };
  // Its message goes on with the Problem's `detail`, which may quote what was typed.
  const safe = type === 'ApiError' ? value?.split(':')[0] : value;
  return { type: type && scrubText(type), value: safe && scrubText(safe) };
}

/** Where the code was, without what it held. */
function frameOnly({ function: name, module, filename, abs_path, lineno, colno, in_app }: StackFrame): StackFrame {
  return { function: name, module, filename: withoutQuery(filename), abs_path: withoutQuery(abs_path), lineno, colno, in_app };
}

/** A frame of an inline script names the page, whose address may hold a token. */
function withoutQuery(url: string): string;
function withoutQuery(url: string | undefined): string | undefined;
function withoutQuery(url: string | undefined): string | undefined {
  return url?.split(/[?#]/)[0];
}

/** The route's id (`/_authenticated/_frame/profile`): a template, never the address. */
function currentRoute(): string | undefined {
  if (!app) return undefined;
  const [, , route] = app.router.getMatchedRoutes(app.router.latestLocation.pathname);
  return route?.id;
}
