// The size budget, run by CI after the build (never by a deploy): one number for the JavaScript
// every visit downloads before the first screen, so that no file name or chunk split can break it.
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';

/**
 * In gzipped bytes. 257 kB when set (December 2026), with room to grow as screens land. Going over
 * is a question, not a fault: look at what arrived, then load it later or raise this on purpose.
 */
const budget = 300_000;

/** The gzipped size of the entry script and of everything the built `index.html` preloads with it. */
export function firstLoadBytes(dist) {
  const page = readFileSync(join(dist, 'index.html'), 'utf8');
  const scripts = page
    .matchAll(/(?:src|href)="\/([^"]+\.js)"/g)
    .map(([, path]) => path)
    .toArray();
  if (scripts.length === 0) throw new Error(`${join(dist, 'index.html')} names no script`);
  return scripts.reduce((total, path) => total + gzipSync(readFileSync(join(dist, path))).length, 0);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const bytes = firstLoadBytes(resolve(import.meta.dirname, '../.cloudflare/output/v1/workers/default/assets'));
  const inKb = (value) => `${(value / 1000).toFixed(1)} kB`;
  console.log(`First load: ${inKb(bytes)} of gzipped JavaScript, budget ${inKb(budget)}.`);
  if (bytes > budget) {
    console.error('::error::The first load is over its budget (apps/web/scripts/bundle-size.mjs).');
    process.exit(1);
  }
}
