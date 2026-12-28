import {
  captureException,
  createReactNativeRewriteFrames,
  debugMetaIntegration,
  expoContextIntegration,
  inboundFiltersIntegration,
  init,
  nativeLinkedErrorsIntegration,
  nativeReleaseIntegration,
  reactNativeErrorHandlersIntegration,
  sdkInfoIntegration,
  setTag,
  setUser,
} from '@sentry/react-native';
import Constants from 'expo-constants';

import { env } from '@/libs/config';

import { createReporting } from './report';

/** The app's one reporting. Importing this module starts it: the root layout does, first. */
export const reporting = createReporting({
  init: (options) => {
    init({
      ...options,
      integrations: [
        // Uncaught errors and unhandled rejections, with their causes.
        reactNativeErrorHandlersIntegration(),
        nativeLinkedErrorsIntegration(),
        // The React Native SDK exports it under this name only.
        // eslint-disable-next-line @typescript-eslint/no-deprecated
        inboundFiltersIntegration(),
        // The release and build number native crashes are sent with.
        nativeReleaseIntegration(),
        sdkInfoIntegration(),
        // What matches a Hermes stack to its source maps.
        createReactNativeRewriteFrames(),
        debugMetaIntegration(),
        // Which over-the-air update is running.
        expoContextIntegration(),
      ],
    });
  },
  captureException,
  setUser,
  setTag,
});

reporting.start({ dsn: env.sentryDsn, production: !__DEV__ && Constants.expoConfig?.extra?.variant === 'production' });
