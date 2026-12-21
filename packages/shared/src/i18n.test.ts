import { describe, expect, it } from 'vitest';

import { Format, ReadingStatus } from '@shelf/contract/model';

import {
  ApiError,
  displayNameRefusalMessageKey,
  errorMessageKey,
  formatLabelKey,
  isLanguage,
  readingStatusLabelKey,
  resources,
  languages as sharedLanguages,
  sharedNamespaces,
  type Language,
} from './index';

const languages = Object.keys(resources) as Language[];

/** Resolves an i18next key such as `domain:format.ebook` the way i18next would, without i18next. */
function translate(language: Language, key: string): unknown {
  const [namespace = '', path = ''] = key.split(':', 2);
  return path
    .split('.')
    .reduce<unknown>((node, part) => (node as Record<string, unknown> | undefined)?.[part], resources[language][namespace as never]);
}

/** Every leaf path of a nested object, e.g. `readingStatus.reading`. */
function keyPaths(node: unknown, prefix = ''): string[] {
  return typeof node !== 'object' || node === null
    ? [prefix]
    : Object.entries(node).flatMap(([key, child]) => keyPaths(child, prefix ? `${prefix}.${key}` : key));
}

const problem = (status: number, code: string) => new ApiError({ kind: 'problem', status, code, title: 'x', detail: 'x', requestId: 'req-1' });

describe('translations', () => {
  it('come in French and English', () => {
    expect(new Set(languages)).toEqual(new Set(['en', 'fr']));
  });

  it('hold the domain and errors namespaces in each language', () => {
    expect(sharedNamespaces).toEqual(['domain', 'errors']);
    for (const language of languages) expect(new Set(Object.keys(resources[language]))).toEqual(new Set(sharedNamespaces));
  });

  it('have identical key sets in French and English', () => {
    expect(new Set(keyPaths(resources.en))).toEqual(new Set(keyPaths(resources.fr)));
  });

  it('have no empty string', () => {
    for (const language of languages) {
      const paths = keyPaths(resources[language]);
      for (const path of paths) {
        const [namespace = '', ...rest] = path.split('.');
        expect(translate(language, `${namespace}:${rest.join('.')}`), `${language} ${path}`).toMatch(/\S/);
      }
    }
  });
});

describe('label keys', () => {
  it.each(Object.values(ReadingStatus))('gives Reading status %s a label in both languages', (status) => {
    for (const language of languages) expect(translate(language, readingStatusLabelKey(status))).toEqual(expect.any(String));
  });

  it('labels the four Reading statuses differently', () => {
    expect(readingStatusLabelKey('not_started')).toBe('domain:readingStatus.not_started');
    expect(new Set(Object.values(ReadingStatus).map((status) => translate('fr', readingStatusLabelKey(status)))).size).toBe(4);
  });

  it.each(Object.values(Format))('gives Format %s a label in both languages', (format) => {
    for (const language of languages) expect(translate(language, formatLabelKey(format))).toEqual(expect.any(String));
  });

  it('says what the French labels say', () => {
    expect(translate('fr', readingStatusLabelKey('abandoned'))).toBe('Abandonné');
    expect(translate('en', formatLabelKey('ebook'))).toBe('Ebook');
  });
});

describe('error messages', () => {
  // Every code the API sends (apps/api/src/error.rs, extract.rs, middleware.rs). Listed by hand:
  // openapi.json types Problem.code as a plain string, with no enum or examples to read them from.
  const apiCodes = [
    'validation',
    'bad_request',
    'malformed_json',
    'unsupported_media_type',
    'payload_too_large',
    'unauthenticated',
    'forbidden',
    'not_found',
    'method_not_allowed',
    'timeout',
    'conflict',
    'rate_limited',
    'upstream',
    'internal',
  ];

  it.each(apiCodes)('has a message for the Problem code %s in both languages', (code) => {
    const key = errorMessageKey(problem(400, code));
    expect(key).toBe(`errors:${code}`);
    for (const language of languages) expect(translate(language, key)).toEqual(expect.any(String));
  });

  it('falls back to a generic message for a code it does not know', () => {
    expect(errorMessageKey(problem(418, 'teapot'))).toBe('errors:generic');
  });

  it('falls back to a generic message for a response that is not a Problem, and for any other error', () => {
    expect(errorMessageKey(new ApiError({ kind: 'unexpected_response', status: 502, body: '<html>' }))).toBe('errors:generic');
    expect(errorMessageKey(new Error('boom'))).toBe('errors:generic');
    expect(errorMessageKey('toString')).toBe('errors:generic');
  });

  it('has its own message for a network failure', () => {
    expect(errorMessageKey(new ApiError({ kind: 'network', cause: undefined }))).toBe('errors:network');
  });

  it('does not treat inherited object keys as codes', () => {
    expect(errorMessageKey(problem(400, 'toString'))).toBe('errors:generic');
  });

  it('does not treat the display-name group as a code', () => {
    expect(errorMessageKey(problem(400, 'displayName'))).toBe('errors:generic');
  });

  it('has a message for each display-name problem and for a taken name', () => {
    for (const reason of ['empty', 'too_long', 'control_characters', 'taken'] as const) {
      for (const language of languages) expect(translate(language, displayNameRefusalMessageKey({ reason }))).toEqual(expect.any(String));
    }
  });

  it("shows any other display-name refusal as the API error's message", () => {
    expect(displayNameRefusalMessageKey({ error: problem(429, 'rate_limited') })).toBe('errors:rate_limited');
    expect(displayNameRefusalMessageKey({ error: new ApiError({ kind: 'network', cause: undefined }) })).toBe('errors:network');
  });
});

describe('languages', () => {
  it('lists every language the resources hold, French first', () => {
    expect(new Set(sharedLanguages)).toEqual(new Set(languages));
    expect(sharedLanguages[0]).toBe('fr');
  });

  it('recognises a language the apps speak, and nothing else', () => {
    expect(isLanguage('en')).toBe(true);
    expect(isLanguage('de')).toBe(false);
    expect(isLanguage(undefined)).toBe(false);
  });
});
