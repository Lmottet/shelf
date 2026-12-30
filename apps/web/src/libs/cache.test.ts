import { QueryClient, type DataTag } from '@tanstack/react-query';

import { describe, expect, it } from 'vitest';

import { patchCached, replaceCached } from './cache';

type Key = DataTag<readonly ['names'], string[], Error>;
const names = ['names'] as const as Key;

/** A read on its way that would answer with what was there before the change. */
function reading(client: QueryClient) {
  const answered = Promise.withResolvers<string[]>();
  const queryFn = () => answered.promise;
  void client.query({ queryKey: names, queryFn }).catch(() => undefined);
  return () => {
    answered.resolve(['old']);
  };
}

describe('writing into the cache', () => {
  it('is not undone by a read begun before it', async () => {
    const client = new QueryClient();
    client.setQueryData(names, ['old']);
    await client.invalidateQueries({ queryKey: names });
    const answer = reading(client);

    await replaceCached(client, names, ['new']);
    answer();
    await Promise.resolve();

    expect(client.getQueryData(names)).toEqual(['new']);
  });

  it('patches what is held, after what has to happen first', async () => {
    const client = new QueryClient();
    client.setQueryData(names, ['a', 'b']);
    const order: unknown[] = [];

    await patchCached(client, names, (held) => held.filter((name) => name !== 'a'), {
      before: async () => {
        order.push(client.getQueryData(names));
        await Promise.resolve();
      },
    });

    expect(order).toEqual([['a', 'b']]);
    expect(client.getQueryData(names)).toEqual(['b']);
  });

  it('patches nothing where nothing is held', async () => {
    const client = new QueryClient();

    await patchCached(client, names, () => ['made up']);

    expect(client.getQueryData(names)).toBeUndefined();
  });
});
