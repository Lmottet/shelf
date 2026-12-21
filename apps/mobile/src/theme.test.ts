import { describe, expect, it } from 'vitest';

import tokens from '../../../packages/shared/src/tokens.css?raw';
import theme from './global.css?raw';

// A variable added to the shared tokens needs a `--color-*` line in this app's `@theme inline`, or
// its class silently does nothing here (ADR 0001). Radius is mapped through its own scale.
const declared = tokens
  .split('\n')
  .map((line) => line.trim())
  .filter((line) => line.startsWith('--'))
  .map((line) => line.slice(2, line.indexOf(':')))
  .filter((name) => name !== 'radius');

describe('global.css', () => {
  it.each([...new Set(declared)])('maps the shared token --%s', (name) => {
    expect(theme).toContain(`--color-${name}: var(--${name});`);
  });
});
