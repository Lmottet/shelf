import { afterEach, describe, expect, it, vi } from 'vitest';

import createConfig from '../../../app.config';

/** What the production EAS profile (eas.json) provides; production refuses to build without it. */
const PRODUCTION_ENV = {
  EXPO_PUBLIC_API_URL: 'https://shelf-api.example.com',
  EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: '1234-abc.apps.googleusercontent.com',
};

afterEach(() => {
  vi.unstubAllEnvs();
});

function build(variant: string | undefined, env: Record<string, string | undefined> = PRODUCTION_ENV) {
  vi.stubEnv('APP_VARIANT', variant);
  for (const [name, value] of Object.entries(env)) vi.stubEnv(name, value);
  const config = createConfig({ config: {}, projectRoot: '.', staticConfigPath: null, packageJsonPath: null });
  const plugins = (config.plugins ?? []) as unknown[];
  const buildProps = plugins.find((p) => Array.isArray(p) && p[0] === 'expo-build-properties') as
    [string, { android: { usesCleartextTraffic: boolean } }] | undefined;
  return { config, cleartext: buildProps?.[1].android.usesCleartextTraffic };
}

describe('the development variant', () => {
  it('installs next to production as "Hexbound (Dev)" with its own package id and scheme', () => {
    const { config } = build('development');
    expect(config.name).toBe('Hexbound (Dev)');
    expect(config.android?.package).toBe('dev.lmottet.shelf.dev');
    expect(config.scheme).toBe('shelf-dev');
  });

  it('allows cleartext HTTP, so it can reach a local API', () => {
    expect(build('development').cleartext).toBe(true);
  });

  it('is the default when no variant is given', () => {
    expect(build(undefined).config.android?.package).toBe('dev.lmottet.shelf.dev');
  });
});

describe('the production variant', () => {
  it('is "Hexbound" with the bare package id and scheme', () => {
    const { config } = build('production');
    expect(config.name).toBe('Hexbound');
    expect(config.android?.package).toBe('dev.lmottet.shelf');
    expect(config.scheme).toBe('shelf');
  });

  it('blocks cleartext HTTP', () => {
    expect(build('production').cleartext).toBe(false);
  });
});

describe('iOS local networking', () => {
  it('is allowed in development only', () => {
    const ats = (v: string): unknown => build(v).config.ios?.infoPlist?.NSAppTransportSecurity;
    expect(ats('development')).toEqual({ NSAllowsLocalNetworking: true });
    expect(ats('production')).toBeUndefined();
  });
});

it('refuses an unknown variant, naming APP_VARIANT', () => {
  expect(() => build('staging')).toThrow('APP_VARIANT');
});

it('declares French and English for Android per-app language settings', () => {
  const plugins = (build('production').config.plugins ?? []) as unknown[];
  const localization = plugins.find((p) => Array.isArray(p) && p[0] === 'expo-localization') as [string, { supportedLocales: string[] }] | undefined;
  expect(localization?.[1].supportedLocales).toEqual(['en', 'fr']);
});

describe('source maps', () => {
  const sentry = (variant: string) =>
    ((build(variant).config.plugins ?? []) as unknown[]).find((p) => Array.isArray(p) && p[0] === '@sentry/react-native/expo');

  it('are uploaded by production builds to the mobile project, with no token in the config', () => {
    expect(sentry('production')).toEqual(['@sentry/react-native/expo', { organization: 'lmottet', project: 'shelf-mobile' }]);
  });

  it('are not uploaded by development builds, so they need no token', () => {
    expect(sentry('development')).toBeUndefined();
  });
});

describe('over-the-air updates', () => {
  it('are on in production, keyed to the native code by its fingerprint', () => {
    const { config } = build('production');
    expect(config.updates?.enabled).toBe(true);
    expect(config.runtimeVersion).toEqual({ policy: 'fingerprint' });
  });

  it('are off in development, which reloads from Metro instead', () => {
    expect(build('development').config.updates?.enabled).toBe(false);
  });
});

describe('the production public values', () => {
  it('must include an HTTPS API URL, so a release never points at a local API', () => {
    expect(() => build('production', { ...PRODUCTION_ENV, EXPO_PUBLIC_API_URL: 'http://localhost:8080' })).toThrow('EXPO_PUBLIC_API_URL');
    expect(() => build('production', { ...PRODUCTION_ENV, EXPO_PUBLIC_API_URL: undefined })).toThrow('EXPO_PUBLIC_API_URL');
  });

  it('must include a Google web client ID, not a placeholder', () => {
    expect(() => build('production', { ...PRODUCTION_ENV, EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: 'REPLACE_ME.apps.googleusercontent.com' })).toThrow(
      'EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID',
    );
    expect(() => build('production', { ...PRODUCTION_ENV, EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: '' })).toThrow('EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID');
  });

  it('are not required in development, which reads .env', () => {
    expect(() => build('development', { EXPO_PUBLIC_API_URL: undefined, EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: undefined })).not.toThrow();
  });
});
