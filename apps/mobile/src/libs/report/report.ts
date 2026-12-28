import type { ReactNativeOptions } from '@sentry/react-native';

import { allowedEvent } from '@shelf/shared';

// Error reports to Sentry (ADR 0015), in a production build with a DSN only. No SDK here (only its
// types): ./index.ts gives the real one. Every JavaScript failure goes through `allowed`, whoever
// captured it. A native crash does not: the native SDK sends it without calling into JavaScript, so
// what it can carry is limited by the options below, which `init` forwards to it.

/** What this app asks of Sentry's SDK. */
export interface ReportingSdk {
  init: (options: ReactNativeOptions) => void;
  captureException: (error: unknown) => void;
  /** Both are synced to the native SDK, for its crashes. */
  setUser: (user: { id: string } | null) => void;
  setTag: (key: string, value: string) => void;
}

/** The expo-updates id of the JavaScript that runs: an update keeps the APK's release. */
const UPDATE_TAG = 'expo.updates.update_id';

export function createReporting(sdk: ReportingSdk) {
  let userId: string | undefined;

  const allowed: NonNullable<ReactNativeOptions['beforeSend']> = (event, { originalException }) => {
    const tag = (name: string) => {
      const value = event.tags?.[name];
      return typeof value === 'string' ? value : undefined;
    };
    return allowedEvent(event, originalException, { userId, tags: { route: tag('route'), [UPDATE_TAG]: tag(UPDATE_TAG) } });
  };

  return {
    start: ({ dsn, production }: { dsn: string | undefined; production: boolean }): void => {
      if (!production || dsn === undefined) return;
      sdk.init({
        dsn,
        environment: 'production',
        // Errors only, and only the integrations ./index.ts names.
        defaultIntegrations: false,
        // The name the native SDK reads; JavaScript's newer `dataCollection` does not reach it.
        // eslint-disable-next-line @typescript-eslint/no-deprecated
        sendDefaultPii: false,
        maxBreadcrumbs: 0,
        attachScreenshot: false,
        attachViewHierarchy: false,
        attachThreads: false,
        enableAutoSessionTracking: false,
        sendClientReports: false,
        enableNetworkEventBreadcrumbs: false,
        enableActivityLifecycleBreadcrumbs: false,
        enableAppLifecycleBreadcrumbs: false,
        enableSystemEventBreadcrumbs: false,
        enableAppComponentBreadcrumbs: false,
        enableCaptureFailedRequests: false,
        enableAutoPerformanceTracing: false,
        enableAppStartTracking: false,
        enableNativeFramesTracking: false,
        enableStallTracking: false,
        beforeSend: allowed,
      });
    },

    /** Hands a failure to Sentry, if reporting is on: `allowed` decides whether it is worth sending. */
    reportError: (error: unknown): void => {
      sdk.captureException(error);
    },

    /** Who is signed in: their UUID and nothing else. */
    identify: (id: string | undefined): void => {
      if (id === userId) return;
      userId = id;
      sdk.setUser(id === undefined ? null : { id });
    },

    /** The screen on show, from expo-router's segments: file names (`[id]`), never an address. */
    route: (segments: readonly string[]): void => {
      sdk.setTag('route', `/${segments.join('/')}`);
    },
  };
}

export type Reporting = ReturnType<typeof createReporting>;
