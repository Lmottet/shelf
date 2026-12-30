/**
 * Writing what a change answered into what is cached, ahead of the read that will follow. A read
 * begun before the change would answer with what was there: it is cancelled first.
 */
import type { DataTag, QueryClient } from '@tanstack/react-query';

/** A query key that says what it holds. */
type Holding<Data> = DataTag<readonly unknown[], Data, unknown>;

export async function replaceCached<Data>(client: QueryClient, queryKey: Holding<Data>, data: NoInfer<Data>): Promise<void> {
  await client.cancelQueries({ queryKey });
  client.setQueryData<Data>(queryKey, data);
}

/** Changes what is held, if anything is. `before` runs once no read can answer, and still sees the old. */
export async function patchCached<Data>(
  client: QueryClient,
  queryKey: Holding<Data>,
  change: (held: Data) => Data,
  { before }: { before?: () => Promise<unknown> } = {},
): Promise<void> {
  await client.cancelQueries({ queryKey });
  await before?.();
  client.setQueryData<Data>(queryKey, (held) => (held === undefined ? undefined : change(held)));
}
