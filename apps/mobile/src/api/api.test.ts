import { afterEach, describe, expect, it, vi } from 'vitest';

import { healthz } from '@shelf/contract';
import { ApiError } from '@shelf/shared';

import { connectApi, connection, unwrap } from './index';

/** Answers every request with `status` and `body`, recording what was sent. */
function stubApi(status: number, body: unknown) {
  const requests: Request[] = [];
  vi.stubGlobal('fetch', (input: Request) => {
    requests.push(input);
    return Promise.resolve(new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } }));
  });
  return requests;
}

const problem = { type: 'about:blank', title: 'Unauthorized', status: 401, detail: 'no session', code: 'unauthenticated', request_id: 'r1' };

let detach: (() => void) | undefined;
afterEach(() => {
  detach?.();
  vi.unstubAllGlobals();
});

describe('the API connection', () => {
  it('calls the configured base URL without cookies or a bearer while signed out', async () => {
    const requests = stubApi(200, { status: 'ok', sha: 'abc' });
    connectApi('https://api.example.com');

    await expect(unwrap(healthz())).resolves.toEqual({ status: 'ok', sha: 'abc' });
    expect(requests[0]?.url).toBe('https://api.example.com/healthz');
    expect(requests[0]?.credentials).toBe('omit');
    expect(requests[0]?.headers.get('authorization')).toBeNull();
  });

  it("sends the attached Session's token as a bearer", async () => {
    const requests = stubApi(200, { status: 'ok', sha: 'abc' });
    connectApi('https://api.example.com');
    detach = connection.attachSession({ token: () => 'tok-1', onUnauthorized: () => undefined });

    await unwrap(healthz());
    expect(requests[0]?.headers.get('authorization')).toBe('Bearer tok-1');
  });

  it('tells the attached Session about a 401', async () => {
    stubApi(401, problem);
    connectApi('https://api.example.com');
    const ended: ApiError[] = [];
    detach = connection.attachSession({ token: () => 'revoked', onUnauthorized: (error) => ended.push(error) });

    await expect(unwrap(healthz())).rejects.toBeInstanceOf(ApiError);
    expect(ended.map((e) => e.code)).toEqual(['unauthenticated']);
  });

  it('stops sending the token once the Session is detached', async () => {
    const requests = stubApi(200, { status: 'ok', sha: 'abc' });
    connectApi('https://api.example.com');
    connection.attachSession({ token: () => 'tok-1', onUnauthorized: () => undefined })();

    await unwrap(healthz());
    expect(requests[0]?.headers.get('authorization')).toBeNull();
  });
});
