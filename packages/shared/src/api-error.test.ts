import { describe, expect, expectTypeOf, it } from 'vitest';

import type { getMeResponse, Me, Problem, updateMeResponse } from '@shelf/contract';

import { ApiError, createUnwrap } from './index';

const me = {
  id: '0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b',
  email: 'ada@example.com',
  role: 'member',
  display_name: 'Ada',
  language: 'fr',
  organiser: false,
} as const;

const problem = (status: number, code: Problem['code']): Problem => ({
  type: `urn:shelf:problem:${code}`,
  title: 'Conflict',
  status,
  detail: 'this display name is taken',
  code,
  request_id: 'req-123',
});

const ignore = () => undefined;

/** The rejection of a promise that must reject. */
async function thrownBy(promise: Promise<unknown>): Promise<unknown> {
  try {
    await promise;
  } catch (error) {
    return error;
  }
  throw new Error('expected the promise to reject');
}

describe('unwrap', () => {
  it('returns the data of a successful response', async () => {
    const unwrap = createUnwrap({ onUnauthorized: ignore });
    const call: Promise<getMeResponse> = Promise.resolve({ status: 200, data: me, headers: new Headers() });

    expectTypeOf(unwrap(call)).resolves.toEqualTypeOf<Me>();
    await expect(unwrap(call)).resolves.toEqual(me);
  });

  it('throws an ApiError that keeps the Problem code, status, title, detail and request id', async () => {
    const unwrap = createUnwrap({ onUnauthorized: ignore });
    const call: Promise<updateMeResponse> = Promise.resolve({ status: 409, data: problem(409, 'conflict'), headers: new Headers() });

    const error = await thrownBy(unwrap(call));

    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({
      kind: 'problem',
      status: 409,
      code: 'conflict',
      title: 'Conflict',
      detail: 'this display name is taken',
      requestId: 'req-123',
    });
  });

  it('keeps how long a refusal says to wait', async () => {
    const unwrap = createUnwrap({ onUnauthorized: ignore });
    const headers = new Headers({ 'retry-after': '42' });
    const call: Promise<getMeResponse> = Promise.resolve({ status: 429, data: problem(429, 'rate_limited'), headers });

    await expect(thrownBy(unwrap(call))).resolves.toMatchObject({ retryAfter: 42 });
  });

  it('reports a 401 to the callback the app supplied, then throws', async () => {
    const reported: unknown[] = [];
    const unwrap = createUnwrap({
      onUnauthorized: (error) => {
        reported.push(error);
      },
    });
    const call: Promise<getMeResponse> = Promise.resolve({ status: 401, data: problem(401, 'unauthenticated'), headers: new Headers() });

    const error = await thrownBy(unwrap(call));

    expect(error).toMatchObject({ kind: 'problem', status: 401, code: 'unauthenticated' });
    expect(reported).toEqual([error]);
  });

  it('does not call the 401 callback for other errors', async () => {
    const reported: unknown[] = [];
    const unwrap = createUnwrap({
      onUnauthorized: (error) => {
        reported.push(error);
      },
    });
    const call: Promise<updateMeResponse> = Promise.resolve({ status: 403, data: problem(403, 'forbidden'), headers: new Headers() });

    await thrownBy(unwrap(call));

    expect(reported).toEqual([]);
  });

  it('throws an unexpected-response ApiError when the error body is not a Problem', async () => {
    const unwrap = createUnwrap({ onUnauthorized: ignore });
    // What Render's edge sends while the API is waking up; the contract mutator hands it over as text.
    const html = '<html><body>502 Bad Gateway</body></html>';
    const call = Promise.resolve({ status: 502, data: html, headers: new Headers() }) as unknown as Promise<getMeResponse>;

    const error = await thrownBy(unwrap(call));

    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ kind: 'unexpected_response', status: 502, code: undefined, requestId: undefined, body: html });
  });

  it('throws a network ApiError when the call never got a response', async () => {
    const unwrap = createUnwrap({ onUnauthorized: ignore });
    const cause = new TypeError('Failed to fetch');

    const error = await thrownBy(unwrap(Promise.reject(cause)));

    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ kind: 'network', status: undefined, code: undefined, cause });
  });
});

// Type-level: both compilers check test files, so these fail the build if the option turns optional again.
// @ts-expect-error onUnauthorized is required: an app that left it out would keep a User on an expired Session.
const withoutOptions = () => createUnwrap();
// @ts-expect-error same, with an options object that leaves it out.
const withoutCallback = () => createUnwrap({});

describe('createUnwrap', () => {
  it('makes each app say what a 401 means for it', () => {
    expect([withoutOptions, withoutCallback]).toHaveLength(2);
  });
});
