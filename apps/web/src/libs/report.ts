import type { QueryClient } from '@tanstack/react-query';
import type { AnyRouter } from '@tanstack/react-router';

import {
  captureException,
  eventFiltersIntegration,
  globalHandlersIntegration,
  init,
  linkedErrorsIntegration,
  type BrowserOptions,
  type ErrorEvent,
  type EventHint,
} from '@sentry/react';

import { allowedEvent, meKeys } from '@shelf/shared';

import { describeBrowser } from '@/utils/browser';

// Error reports to Sentry (ADR 0015), in a production build with a DSN only. Everything that would
// be sent goes through `allowed`, whoever captured it: the query client, the router's error screen
// or a global handler. One error object is one event: the SDK skips one it has already captured.

/** The app being reported on: where it is, and who is signed in. */
const reported: { app?: { router: AnyRouter; queryClient: QueryClient } } = {};

export function reportsAbout(router: AnyRouter, queryClient: QueryClient): void {
  reported.app = { router, queryClient };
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
    integrations: [globalHandlersIntegration(), linkedErrorsIntegration(), eventFiltersIntegration()],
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

/** What leaves is the list both apps share; here, who is signed in, where they are and on what. */
function allowed(event: ErrorEvent, { originalException }: EventHint): ErrorEvent | null {
  const userId = reported.app?.queryClient.getQueryData(meKeys.detail())?.id;
  const { browser, os } = describeBrowser(navigator.userAgent, navigator.maxTouchPoints);
  return allowedEvent(event, originalException, { userId, tags: { route: currentRoute(), browser_name: browser, os_name: os } });
}

/** The route's id (`/_authenticated/_frame/profile`): a template, never the address. */
function currentRoute(): string | undefined {
  const { app } = reported;
  if (!app) return undefined;
  const route = app.router.getMatchedRoutes(app.router.latestLocation.pathname).at(2) as { id: string } | undefined;
  return route?.id;
}
