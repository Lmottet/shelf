import { randomBytes } from 'node:crypto';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import { firstLoadBytes } from './bundle-size.mjs';

const made = [];

/** A build whose page is `head`, with each asset filled with bytes gzip cannot shrink. */
function aBuild(head, assets) {
  const dist = mkdtempSync(join(tmpdir(), 'bundle-size-'));
  made.push(dist);
  mkdirSync(join(dist, 'assets'));
  writeFileSync(join(dist, 'index.html'), `<html><head>${head}</head><body></body></html>`);
  for (const [name, bytes] of Object.entries(assets)) writeFileSync(join(dist, 'assets', name), randomBytes(bytes));
  return dist;
}

afterEach(() => {
  for (const dist of made.splice(0)) rmSync(dist, { recursive: true });
});

describe('the first load', () => {
  it('is the entry script and what the page preloads, gzipped, without styles or lazy chunks', () => {
    const dist = aBuild(
      `<script type="module" crossorigin src="/assets/index.js"></script>
       <link rel="modulepreload" crossorigin href="/assets/vendor.js">
       <link rel="stylesheet" crossorigin href="/assets/index.css">`,
      { 'index.js': 1000, 'vendor.js': 3000, 'index.css': 50_000, 'lazy.js': 50_000 },
    );

    const bytes = firstLoadBytes(dist);

    // Random bytes: gzip only adds its own few dozen.
    expect(bytes).toBeGreaterThanOrEqual(4000);
    expect(bytes).toBeLessThan(4100);
  });

  it('is refused when the page names no script, so that the check cannot pass on nothing', () => {
    const dist = aBuild('', {});

    expect(() => firstLoadBytes(dist)).toThrow('names no script');
  });
});
