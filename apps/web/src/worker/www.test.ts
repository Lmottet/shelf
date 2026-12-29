import { describe, expect, it } from 'vitest';

import www from './www';

const ask = (address: string) => www.fetch(new Request(address));

describe('the www address', () => {
  it.each([
    ['https://www.hexbound.page/', 'https://hexbound.page/'],
    ['https://www.hexbound.page/blog/germinal?from=feed', 'https://hexbound.page/blog/germinal?from=feed'],
    ['https://www.hexbound.page//elsewhere.test', 'https://hexbound.page//elsewhere.test'],
  ])('sends %s to the bare domain', (from, to) => {
    const response = ask(from);

    expect(response.status).toBe(301);
    expect(response.headers.get('location')).toBe(to);
  });
});
