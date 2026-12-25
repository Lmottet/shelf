// Fails when a migration this change adds does not sort after every migration
// already on the base commit. Usage: node infra/check-migration-order.mjs <base>
import { execFileSync } from 'node:child_process';
import { basename } from 'node:path';

const base = process.argv[2];
if (!base) {
  console.error('usage: node infra/check-migration-order.mjs <base>');
  process.exit(2);
}

const dir = 'apps/api/migrations';
const git = (...args) =>
  execFileSync('git', args, { encoding: 'utf8' })
    .split('\n')
    .filter(Boolean)
    .map((path) => basename(path));
// The digits before the first underscore, as sqlx reads them.
const version = (name) => BigInt(name.split('_')[0]);

const merged = git('ls-tree', '--name-only', base, `${dir}/`);
const newest = merged.reduce((max, name) => (version(name) > max ? version(name) : max), 0n);
const late = git('diff', '--name-only', '--diff-filter=A', `${base}...HEAD`, '--', dir).filter((name) => version(name) <= newest);
if (late.length > 0) {
  console.error(`::error::These migrations sort before ${newest}, already merged: ${late.join(', ')}. Renumber them.`);
  process.exit(1);
}
