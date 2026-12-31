// What `update:production` runs (publish-update.mjs, README "Releases"). `eas update` bundles the
// JavaScript on this machine and never reads eas.json's build profiles, while Expo CLI inlines
// EXPO_PUBLIC_* from the shell or the local .env, which hold development values. So the update runs
// with the production profile's env instead, and carries exactly what the production APK was built with.

interface Profile {
  channel?: string;
  env?: Record<string, string>;
}
interface EasJson {
  build?: Record<string, Profile | undefined>;
}
type Env = Record<string, string | undefined>;

/**
 * What uploads the update's source maps, after `eas update`, which does not: run it with the same
 * env. The organization and project come from app.config.ts's plugin.
 */
export const UPLOAD_COMMAND = 'pnpm exec sentry-expo-upload-sourcemaps dist';

/** The upload only warns when there is no map and succeeds: `files` of the update's `dist` say. */
export function assertSourceMap(files: string[]): void {
  if (files.some((file) => /[/\\]android[/\\][^/\\]+\.map$/.test(file))) return;
  throw new Error('eas update left no Android source map in dist, so no stack of this update could be read');
}

/**
 * An update reaches every installed app at once, so it ships only what main holds: `changes` is
 * `git status --porcelain`, `isOnMain` whether HEAD is in a freshly fetched origin/main.
 */
export function assertPublishable({ changes, isOnMain }: { changes: string; isOnMain: boolean }): void {
  if (changes.trim()) throw new Error(`the checkout has uncommitted changes, which the update would carry:\n${changes.trimEnd()}`);
  if (!isOnMain) throw new Error('HEAD is not on origin/main: merge it first, or check out the commit of main to publish');
}

export function productionUpdate(easJson: EasJson, shellEnv: Env, message: string): { command: string; env: Env } {
  if (!shellEnv.SENTRY_AUTH_TOKEN) {
    throw new Error('SENTRY_AUTH_TOKEN is not set: the update could not upload its source maps (README, "Over-the-air update")');
  }
  const profile = easJson.build?.production;
  if (!profile?.channel) throw new Error('eas.json has no production build profile with a channel');
  if (profile.env?.APP_VARIANT !== 'production') {
    throw new Error('eas.json build.production.env must set APP_VARIANT to "production"');
  }
  // Run through a shell (eas is eas.cmd on Windows), so the message loses what cmd or sh would read.
  const safeMessage = message
    .replace(/["%$`\\!]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
  return {
    // The channel the production APKs were built on (not --auto, which would pick the EAS branch
    // from the git branch). eas-cli requires --environment for SDK 55 and later.
    command: `eas update --channel "${profile.channel}" --environment production --platform android --non-interactive --message "${safeMessage}"`,
    // Values already set beat .env files in Expo CLI; EXPO_NO_DOTENV makes sure none is read at all.
    env: { ...shellEnv, ...profile.env, EXPO_NO_DOTENV: '1' },
  };
}
