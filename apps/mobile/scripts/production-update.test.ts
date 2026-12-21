import { describe, expect, it } from 'vitest';

import { productionUpdate } from './production-update';

const easJson = {
  build: {
    production: {
      channel: 'production',
      env: {
        APP_VARIANT: 'production',
        EXPO_PUBLIC_API_URL: 'https://shelf-api.example.com',
        EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: '1234-abc.apps.googleusercontent.com',
      },
    },
  },
};

const devShell = {
  PATH: '/usr/bin',
  APP_VARIANT: 'development',
  EXPO_PUBLIC_API_URL: 'http://localhost:8080',
};

describe('productionUpdate', () => {
  it("bundles with the production profile's values, whatever the shell holds", () => {
    const { env } = productionUpdate(easJson, devShell);
    expect(env).toMatchObject({
      PATH: '/usr/bin',
      APP_VARIANT: 'production',
      EXPO_PUBLIC_API_URL: 'https://shelf-api.example.com',
      EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: '1234-abc.apps.googleusercontent.com',
    });
  });

  it('keeps a local .env out of the bundle', () => {
    expect(productionUpdate(easJson, devShell).env.EXPO_NO_DOTENV).toBe('1');
  });

  it('publishes to the channel production builds listen on', () => {
    expect(productionUpdate(easJson, devShell).args).toEqual([
      'update',
      '--channel',
      'production',
      '--environment',
      'production',
      '--platform',
      'android',
      '--auto',
    ]);
  });

  it('refuses a production profile that does not build the production variant', () => {
    const wrong = { build: { production: { ...easJson.build.production, env: { APP_VARIANT: 'development' } } } };
    expect(() => productionUpdate(wrong, devShell)).toThrow('APP_VARIANT');
    expect(() => productionUpdate({ build: {} }, devShell)).toThrow('production');
  });
});
