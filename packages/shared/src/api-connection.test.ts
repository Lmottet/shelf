import { describe, expect, it } from 'vitest';

import { ApiError, createApiConnection, isUnauthorized, queryDefaults, shouldRetryQuery } from './index';

/** A contract result for a 401: what the API answers when the Session is missing or ended. */
const unauthorizedAnswer = () =>
  Promise.resolve({
    status: 401,
    data: { type: 'about:blank', title: 'Unauthorized', status: 401, detail: 'no session', code: 'unauthenticated', request_id: 'req-1' },
  });
const problem = (status: number, code: string) => new ApiError({ kind: 'problem', status, code, title: code, detail: code, requestId: 'req-1' });

describe('the API connection', () => {
  it('sends no bearer until a Session with a token is attached', () => {
    const connection = createApiConnection();
    expect(connection.bearer()).toBeUndefined();

    connection.attachSession({ token: () => 'tok-1', onUnauthorized: () => undefined });
    expect(connection.bearer()).toBe('tok-1');
  });

  it('tells the attached Session about a 401 from unwrap', async () => {
    const connection = createApiConnection();
    const ended: (string | undefined)[] = [];
    connection.attachSession({
      onUnauthorized: (error) => {
        ended.push(error.code);
      },
    });

    const call = connection.unwrap(unauthorizedAnswer());
    await expect(call).rejects.toBeInstanceOf(ApiError);
    expect(ended).toEqual(['unauthenticated']);
  });

  it.each([
    ['signed out', undefined],
    ['signed in again', 'tok-2'],
  ])('ignores a 401 answering a call made before the User %s', async (_, tokenNow) => {
    const connection = createApiConnection();
    const ended: ApiError[] = [];
    let token: string | undefined = 'tok-1';
    connection.attachSession({
      token: () => token,
      onUnauthorized: (error) => {
        ended.push(error);
      },
    });

    const call = connection.unwrap(unauthorizedAnswer());
    token = tokenNow;

    // The caller still gets the error; only the Session is left alone.
    await expect(call).rejects.toMatchObject({ status: 401 });
    expect(ended).toEqual([]);
  });

  it('only throws a 401 from unwrapQuiet', async () => {
    const connection = createApiConnection();
    const ended: ApiError[] = [];
    connection.attachSession({
      onUnauthorized: (error) => {
        ended.push(error);
      },
    });

    const call = connection.unwrapQuiet(unauthorizedAnswer());
    await expect(call).rejects.toMatchObject({ status: 401 });
    expect(ended).toEqual([]);
  });

  it('forgets a detached Session, but not one attached after it', async () => {
    const connection = createApiConnection();
    const detachFirst = connection.attachSession({ token: () => 'first', onUnauthorized: () => undefined });
    connection.attachSession({ token: () => 'second', onUnauthorized: () => undefined });

    detachFirst();
    expect(connection.bearer()).toBe('second');

    const detachThird = connection.attachSession({ token: () => 'third', onUnauthorized: () => undefined });
    detachThird();
    expect(connection.bearer()).toBeUndefined();
    const call = connection.unwrap(unauthorizedAnswer());
    await expect(call).rejects.toBeInstanceOf(ApiError);
  });
});

describe('isUnauthorized', () => {
  it('is true for a 401 only', () => {
    expect(isUnauthorized(problem(401, 'unauthenticated'))).toBe(true);
    expect(isUnauthorized(problem(403, 'forbidden'))).toBe(false);
    expect(isUnauthorized(new ApiError({ kind: 'network', cause: undefined }))).toBe(false);
    expect(isUnauthorized(new Error('401'))).toBe(false);
  });
});

describe('the query retry policy', () => {
  it('tries once more when the API may be waking up', () => {
    expect(shouldRetryQuery(0, new ApiError({ kind: 'network', cause: undefined }))).toBe(true);
    expect(shouldRetryQuery(0, problem(503, 'internal'))).toBe(true);
    expect(shouldRetryQuery(0, new ApiError({ kind: 'unexpected_response', status: 502, body: '<html>' }))).toBe(true);
  });

  it('tries only once', () => {
    expect(shouldRetryQuery(1, new ApiError({ kind: 'network', cause: undefined }))).toBe(false);
  });

  it('never retries a 4xx, so a 401 ends the Session at once', () => {
    expect(shouldRetryQuery(0, problem(401, 'unauthenticated'))).toBe(false);
    expect(shouldRetryQuery(0, problem(404, 'not_found'))).toBe(false);
  });

  it('is what both apps use, and mutations never retry', () => {
    expect(queryDefaults.queries.retry).toBe(shouldRetryQuery);
    expect(queryDefaults.mutations.retry).toBe(false);
  });
});
