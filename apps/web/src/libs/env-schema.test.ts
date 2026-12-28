import { describe, expect, it } from 'vitest';

import { parseEnv } from './env-schema';

describe('parseEnv', () => {
  it('accepts an http(s) URL and drops a trailing slash', () => {
    expect(parseEnv({ VITE_API_URL: 'https://api.example.com/' })).toEqual({ VITE_API_URL: 'https://api.example.com' });
  });

  it('takes an empty error reporting DSN, as CI gives an unset variable, for none', () => {
    expect(parseEnv({ VITE_API_URL: 'https://api.example.com', VITE_SENTRY_DSN: '' }).VITE_SENTRY_DSN).toBeUndefined();
  });

  it('names the variable when it is missing', () => {
    expect(() => parseEnv({})).toThrow(/VITE_API_URL/);
  });

  it.each(['not a url', 'ftp://api.example.com', ''])('refuses %j, naming the variable and what it expects', (value) => {
    const parse = () => parseEnv({ VITE_API_URL: value });
    expect(parse).toThrow(/VITE_API_URL/);
    expect(parse).toThrow(/must be an http\(s\) URL/);
  });
});
