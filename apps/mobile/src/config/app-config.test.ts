import { afterEach, describe, expect, it } from 'vitest';

import createConfig from '../../app.config';

const original = process.env.APP_VARIANT;
afterEach(() => {
  if (original === undefined) delete process.env.APP_VARIANT;
  else process.env.APP_VARIANT = original;
});

function build(variant: string | undefined) {
  if (variant === undefined) delete process.env.APP_VARIANT;
  else process.env.APP_VARIANT = variant;
  const config = createConfig({ config: {} as never, projectRoot: '.', staticConfigPath: null, packageJsonPath: null });
  const plugins = (config.plugins ?? []) as unknown[];
  const buildProps = plugins.find((p) => Array.isArray(p) && p[0] === 'expo-build-properties') as
    [string, { android: { usesCleartextTraffic: boolean } }] | undefined;
  return { config, cleartext: buildProps?.[1].android.usesCleartextTraffic };
}

describe('the development variant', () => {
  it('installs next to production as "Shelf (Dev)" with its own package id and scheme', () => {
    const { config } = build('development');
    expect(config.name).toBe('Shelf (Dev)');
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
  it('is "Shelf" with the bare package id and scheme', () => {
    const { config } = build('production');
    expect(config.name).toBe('Shelf');
    expect(config.android?.package).toBe('dev.lmottet.shelf');
    expect(config.scheme).toBe('shelf');
  });

  it('blocks cleartext HTTP', () => {
    expect(build('production').cleartext).toBe(false);
  });
});

describe('iOS local networking', () => {
  it('is allowed in development only', () => {
    const ats = (v: string) => build(v).config.ios?.infoPlist?.NSAppTransportSecurity;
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
