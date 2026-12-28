const { getSentryExpoConfig } = require('@sentry/react-native/metro');
const { withUniwindConfig } = require('uniwind/metro');

// Expo's config, plus a debug id in each bundle and its source map, which is how Sentry matches
// them. Nothing of its web replay or feedback, and no sentry.options.json: it would start the native
// SDK without the restrictions src/libs/report gives it.
const config = getSentryExpoConfig(__dirname, { includeWebReplay: false, includeWebFeedback: false, optionsFile: false });

module.exports = withUniwindConfig(config, {
  cssEntryFile: './src/global.css',
  dtsFile: './uniwind-types.d.ts',
});
