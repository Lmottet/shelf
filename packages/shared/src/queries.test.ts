import { QueryClient } from '@tanstack/query-core';

import { afterEach, describe, expect, expectTypeOf, it } from 'vitest';

import type { Me } from '@shelf/contract/model';

import { meKeys, meQueryOptions } from './index';

const ada: Me = { id: 'u1', email: 'ada@example.com', role: 'member', display_name: 'Ada', language: 'fr', organiser: false };

describe('meQueryOptions', () => {
  const client = new QueryClient();
  afterEach(() => {
    client.clear();
  });

  it('loads the signed-in User with the client function the app passes in', async () => {
    const signals: AbortSignal[] = [];
    const options = meQueryOptions((signal) => {
      signals.push(signal);
      return Promise.resolve(ada);
    });

    await expect(client.query(options)).resolves.toEqual(ada);
    expect(signals).toHaveLength(1);
  });

  it('caches the User under the detail key, typed as Me', async () => {
    await client.query(meQueryOptions(() => Promise.resolve(ada)));

    const cached = client.getQueryData(meKeys.detail());
    expectTypeOf(cached).toEqualTypeOf<Me | undefined>();
    expect(cached).toEqual(ada);
  });

  it('uses the same key in every app', () => {
    expect(meKeys.detail()).toEqual(['me', 'detail']);
    expect(meQueryOptions(() => Promise.resolve(ada)).queryKey).toEqual(meKeys.detail());
  });

  it('marks the User stale when the app invalidates every me query', async () => {
    await client.query(meQueryOptions(() => Promise.resolve(ada)));

    await client.invalidateQueries({ queryKey: meKeys.all });

    expect(client.getQueryState(meKeys.detail())?.isInvalidated).toBe(true);
  });
});
