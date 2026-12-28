import { describe, expect, it } from 'vitest';

import { envProblems, parseEnv, resolveApiUrl } from './env';

const valid: Record<string, string | undefined> = {
  EXPO_PUBLIC_API_URL: 'https://shelf-api.example.com',
  EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: '1234-abc.apps.googleusercontent.com',
};

describe('parseEnv', () => {
  it('reads a complete configuration', () => {
    expect(parseEnv(valid)).toEqual({
      apiUrl: 'https://shelf-api.example.com',
      googleWebClientId: '1234-abc.apps.googleusercontent.com',
    });
  });

  it.each(['EXPO_PUBLIC_API_URL', 'EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID'])('names %s when it is missing', (name) => {
    const raw = Object.fromEntries(Object.entries(valid).filter(([key]) => key !== name));
    expect(() => parseEnv(raw)).toThrow(name);
  });

  it('treats an empty value (an unset line in .env) as missing', () => {
    expect(() => parseEnv({ ...valid, EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: '' })).toThrow('EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID');
  });

  it('rejects an API URL that is not a URL', () => {
    expect(() => parseEnv({ ...valid, EXPO_PUBLIC_API_URL: 'not a url' })).toThrow('EXPO_PUBLIC_API_URL must be a URL');
  });

  it('rejects a client ID that is not a Google web client ID', () => {
    expect(() => parseEnv({ ...valid, EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: 'REPLACE_ME.apps.googleusercontent.com' })).toThrow(
      'EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID must be the Google web client ID',
    );
  });

  it('reports every problem at once', () => {
    expect(() => parseEnv({})).toThrow(/EXPO_PUBLIC_API_URL[\s\S]*EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID/);
  });

  it('drops a trailing slash, since the contract appends paths that start with one', () => {
    expect(parseEnv({ ...valid, EXPO_PUBLIC_API_URL: 'https://shelf-api.example.com/' }).apiUrl).toBe('https://shelf-api.example.com');
  });
});

describe('envProblems', () => {
  it('finds none in a complete configuration', () => {
    expect(envProblems(valid)).toEqual([]);
  });

  it('accepts a local http API outside production', () => {
    expect(envProblems({ ...valid, EXPO_PUBLIC_API_URL: 'http://localhost:8080' })).toEqual([]);
  });

  it('requires an https API in production, so a release never points at a local API', () => {
    expect(envProblems({ ...valid, EXPO_PUBLIC_API_URL: 'http://localhost:8080' }, { production: true })).toEqual([
      'EXPO_PUBLIC_API_URL must be an https:// URL',
    ]);
  });
});

describe('resolveApiUrl', () => {
  it('points Android at the emulator host alias for localhost', () => {
    expect(resolveApiUrl('http://localhost:8080', 'android')).toBe('http://10.0.2.2:8080');
  });

  it('leaves localhost alone on iOS', () => {
    expect(resolveApiUrl('http://localhost:8080', 'ios')).toBe('http://localhost:8080');
  });

  it('leaves real hosts alone on Android', () => {
    expect(resolveApiUrl('https://shelf-api.example.com', 'android')).toBe('https://shelf-api.example.com');
  });
});
