import { describe, expect, it } from 'vitest';

import openapi from '../../../openapi.json';
import { ApiError, createUnwrap } from './api-error';
import { apiErrorFingerprint, isExpected, scrubText } from './error-report';
import examples from './rule-examples.json';

const unwrap = createUnwrap({ onUnauthorized: () => undefined });

/** The error `unwrap` throws for this answer of the API. */
async function errorOf(status: number, code: string | undefined, method = 'GET', path = '/editions'): Promise<ApiError> {
  const data = code === undefined ? '<html>' : { code, status, title: code, detail: 'the note “Ursule” is refused', request_id: 'req-1' };
  const failed = await thrownBy(Promise.resolve({ status, data, request: { method, path } }));
  if (!(failed instanceof ApiError)) throw new Error('unwrap did not throw an ApiError');
  return failed;
}

/** What `unwrap` throws for this call. */
async function thrownBy(call: Parameters<typeof unwrap>[0]): Promise<unknown> {
  try {
    return await unwrap(call);
  } catch (error) {
    return error;
  }
}

async function networkError(cause: unknown): Promise<unknown> {
  return thrownBy(Promise.reject(cause as Error));
}

function errorNamed(name: string, message: string): Error {
  const error = new Error(message);
  return Object.defineProperty(error, 'name', { value: name });
}

async function expectExpected(error: Promise<unknown>) {
  expect(isExpected(await error)).toBe(true);
}

describe('which failures are expected, and so never reported', () => {
  it.each([
    [401, 'unauthenticated'],
    [403, 'forbidden'],
    [404, 'not_found'],
    [409, 'conflict'],
    [422, 'validation'],
    [429, 'rate_limited'],
    [502, 'upstream'],
    [503, 'unavailable'],
    [503, 'bot_disconnected'],
    // The host answering for a sleeping or restarting API.
    [502, undefined],
    [503, undefined],
    [504, undefined],
    [404, undefined],
  ])('expects %i %s', async (status, code) => {
    expect(isExpected(await errorOf(status, code))).toBe(true);
  });

  it.each([
    [500, 'internal'],
    [500, undefined],
    [502, 'image_storage_failed'],
    [503, 'image_storage_unavailable'],
    [408, 'timeout'],
    // The app sent something the API cannot read: the app’s bug.
    [400, 'bad_request'],
    [400, 'malformed_json'],
    [405, 'method_not_allowed'],
    [415, 'unsupported_media_type'],
  ])('reports %i %s', async (status, code) => {
    expect(isExpected(await errorOf(status, code))).toBe(false);
  });

  it('expects no answer at all: offline, or a timeout while the API wakes', async () => {
    const timedOut = errorNamed('TimeoutError', 'Request timed out');
    await expectExpected(networkError(new TypeError('Failed to fetch')));
    await expectExpected(networkError(timedOut));
  });

  it('reports an answer that could not be read', async () => {
    const unreadable = new SyntaxError('Unexpected token');
    const thrown = await networkError(unreadable);
    expect(isExpected(thrown)).toBe(false);
  });

  it.each([
    'Failed to fetch',
    'NetworkError when attempting to fetch resource.',
    'Load failed',
    'Failed to fetch dynamically imported module: https://x.test/assets/a.js',
    'error loading dynamically imported module',
    'Importing a module script failed.',
  ])('expects the browser’s own "%s"', (message) => {
    expect(isExpected(new TypeError(message))).toBe(true);
  });

  it('expects a cancelled request, and reports a crash', () => {
    const cancelled = errorNamed('AbortError', 'cancelled');
    expect(isExpected(cancelled)).toBe(true);
    expect(isExpected(new TypeError('x.map is not a function'))).toBe(false);
    expect(isExpected('thrown text')).toBe(false);
  });
});

interface Parameter {
  in: string;
  name: string;
  schema?: { type?: string | readonly string[]; format?: string };
}

describe('how API errors are grouped', () => {
  it('groups them by operation, status and code, ids aside', async () => {
    const first = await errorOf(500, 'internal', 'GET', '/editions/01936f7e-0000-7000-8000-000000000001');
    const second = await errorOf(500, 'internal', 'GET', '/editions/01936f7e-0000-7000-8000-000000000002?x=1');
    expect(apiErrorFingerprint(first)).toEqual(['api', 'GET /editions/{id}', '500', 'internal']);
    expect(apiErrorFingerprint(second)).toEqual(apiErrorFingerprint(first));
  });

  it('tells operations, statuses and codes apart', async () => {
    const all = [
      await errorOf(500, 'internal', 'GET', '/tags'),
      await errorOf(500, 'internal', 'POST', '/tags'),
      await errorOf(500, 'internal', 'GET', '/users'),
      await errorOf(500, undefined, 'GET', '/tags'),
      await errorOf(408, 'timeout', 'GET', '/tags'),
    ].map((error) => apiErrorFingerprint(error)?.join(' '));
    expect(new Set(all).size).toBe(all.length);
  });

  it('leaves no parameter of any path of the contract in the operation', async () => {
    const paths = openapi.paths as unknown as Record<string, Record<string, { parameters?: readonly Parameter[] }>>;
    for (const [template, operations] of Object.entries(paths)) {
      const declared = Object.values(operations).flatMap((operation) => operation.parameters ?? []);
      let path = template;
      let expected = template;
      for (const [whole, name] of template.matchAll(/\{(\w+)\}/g)) {
        const schema = declared.find((parameter) => parameter.in === 'path' && parameter.name === name)?.schema;
        // Shaped like what the contract says is sent there.
        const isUuid = schema?.format === 'uuid';
        const other = schema?.type === 'integer' ? '2026' : 'not-an-id';
        path = path.replace(whole, () => (isUuid ? '01936f7e-0000-7000-8000-000000000001' : other));
        if (isUuid) expected = expected.replace(whole, '{id}');
      }
      const { operation } = await errorOf(500, 'internal', 'GET', path);
      expect(operation).toBe(`GET ${expected}`);
    }
  });
});

describe('what is scrubbed from error text', () => {
  it.each(examples.scrubbedText)('scrubs "$input"', ({ input, value }) => {
    expect(scrubText(input)).toBe(value);
  });

  // Only a browser's messages hold these: the fragment of /link-discord is a token.
  it('drops a path that carries a query or a fragment', () => {
    expect(scrubText('cannot open /link-discord#s3cr3t now')).toBe('cannot open ? now');
    expect(scrubText('bad /search?q=Ursule')).toBe('bad ?');
  });

  it('reads every line', () => {
    expect(scrubText('first\nbo@example.com\tlast')).toBe('first\n?\tlast');
  });

  it('keeps a time of day', () => {
    expect(scrubText('at 12:30:45 it failed')).toBe('at 12:30:45 it failed');
  });
});
