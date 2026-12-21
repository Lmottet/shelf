import { http, HttpResponse } from 'msw';
import { describe, expect, it, vi } from 'vitest';

import { getMeUrl, me } from '@shelf/contract';
import { ApiError } from '@shelf/shared';

import { aMe, apiUrl, aProblem, meHandler } from '@/test/api';
import { server } from '@/test/server';

import { setUnauthorizedHandler, unwrap } from './api';

describe('the configured API client', () => {
  it('calls VITE_API_URL and returns the data', async () => {
    const ada = aMe();
    server.use(meHandler(ada));

    await expect(unwrap(me())).resolves.toEqual(ada);
  });

  it('sends the Session cookie, which lives on the API host', async () => {
    // MSW's Node interceptor does not carry `credentials` through, so read it off the outgoing request.
    const fetchSpy = vi.spyOn(globalThis, 'fetch');
    server.use(meHandler(aMe()));

    await unwrap(me());

    const [request] = fetchSpy.mock.calls[0] ?? [];
    expect(request).toBeInstanceOf(Request);
    expect((request as Request).credentials).toBe('include');
  });

  it('throws the Problem as an ApiError', async () => {
    server.use(meHandler(aProblem(500, 'internal', { request_id: 'req-42' })));

    const call = unwrap(me());

    await expect(call).rejects.toBeInstanceOf(ApiError);
    await expect(call).rejects.toMatchObject({ kind: 'problem', status: 500, code: 'internal', requestId: 'req-42' });
  });

  it('reports a 401 to the unauthorized handler', async () => {
    const onUnauthorized = vi.fn();
    const restore = setUnauthorizedHandler(onUnauthorized);
    server.use(meHandler(aProblem(401, 'unauthenticated')));

    await expect(unwrap(me())).rejects.toMatchObject({ status: 401, code: 'unauthenticated' });
    expect(onUnauthorized).toHaveBeenCalledOnce();
    restore();
  });

  it('turns no response into a network ApiError', async () => {
    const url = apiUrl(getMeUrl());
    server.use(http.get(url, () => HttpResponse.error()));

    await expect(unwrap(me())).rejects.toMatchObject({ kind: 'network' });
  });
});
