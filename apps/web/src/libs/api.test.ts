import { http, HttpResponse } from 'msw';
import { describe, expect, it, vi } from 'vitest';

import { getGetMeUrl, getMe } from '@shelf/contract';
import { ApiError } from '@shelf/shared';

import { aMe, apiUrl, aProblem, meHandler } from '@/test/api';
import { server } from '@/test/server';

import { connection, unwrap } from './api';

/** About how long the API's host takes to wake from sleep. */
const aMinute = () =>
  new Promise((resolve) => {
    setTimeout(resolve, 60_000);
  });

describe('the configured API client', () => {
  it('calls VITE_API_URL and returns the data', async () => {
    const ada = aMe();
    server.use(meHandler(ada));

    await expect(unwrap(getMe())).resolves.toEqual(ada);
  });

  it('sends the Session cookie, which lives on the API host', async () => {
    // MSW's Node interceptor does not carry `credentials` through, so read it off the outgoing request.
    const fetchSpy = vi.spyOn(globalThis, 'fetch');
    server.use(meHandler(aMe()));

    await unwrap(getMe());

    const [request] = fetchSpy.mock.calls[0] ?? [];
    expect(request).toBeInstanceOf(Request);
    expect((request as Request).credentials).toBe('include');
  });

  it('throws the Problem as an ApiError', async () => {
    server.use(meHandler(aProblem(500, 'internal', { request_id: 'req-42' })));

    const call = unwrap(getMe());

    await expect(call).rejects.toBeInstanceOf(ApiError);
    await expect(call).rejects.toMatchObject({ kind: 'problem', status: 500, code: 'internal', requestId: 'req-42' });
  });

  it('reports a 401 to the attached Session', async () => {
    const onUnauthorized = vi.fn();
    const detach = connection.attachSession({ onUnauthorized });
    server.use(meHandler(aProblem(401, 'unauthenticated')));

    await expect(unwrap(getMe())).rejects.toMatchObject({ status: 401, code: 'unauthenticated' });
    expect(onUnauthorized).toHaveBeenCalledOnce();
    detach();
  });

  it('waits for an API that is waking up instead of giving up after ky’s 10 s', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    try {
      const url = apiUrl(getGetMeUrl());
      server.use(
        http.get(url, async () => {
          await aMinute();
          return HttpResponse.json(aMe());
        }),
      );
      const call = unwrap(getMe());
      await vi.advanceTimersByTimeAsync(60_000);
      await expect(call).resolves.toMatchObject({ email: aMe().email });
    } finally {
      vi.useRealTimers();
    }
  });

  it('turns no response into a network ApiError', async () => {
    const url = apiUrl(getGetMeUrl());
    server.use(http.get(url, () => HttpResponse.error()));

    await expect(unwrap(getMe())).rejects.toMatchObject({ kind: 'network' });
  });
});
