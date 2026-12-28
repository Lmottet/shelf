import { flush, getClient, type ErrorEvent } from '@sentry/react';
import { afterEach } from 'vitest';

import { startReporting } from '@/libs/report';

/**
 * Turns reporting on, as a production build with a DSN does, and keeps what would leave the browser.
 * `sent()` waits for the SDK, then answers every event; `payload()` is every envelope, as text.
 */
export function startTestReporting() {
  const envelopes: unknown[] = [];
  startReporting({
    dsn: 'https://public@sentry.test/1',
    release: 'abc123',
    transport: () => ({
      send: (envelope) => {
        envelopes.push(envelope);
        return Promise.resolve({});
      },
      flush: () => Promise.resolve(true),
    }),
  });

  return {
    async sent(): Promise<ErrorEvent[]> {
      await flush();
      return envelopes.flatMap((envelope) => {
        const items = (envelope as [unknown, [{ type: string }, unknown][]])[1];
        return items.filter(([header]) => header.type === 'event').map(([, event]) => event as ErrorEvent);
      });
    },
    async payload(): Promise<string> {
      await flush();
      return JSON.stringify(envelopes);
    },
  };
}

afterEach(async () => {
  await getClient()?.close();
});
