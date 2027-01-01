import { describe, expect, it } from 'vitest';

import { cn } from './cn';

describe('cn', () => {
  it('lets a later width win over the page column', () => {
    expect(cn('max-w-column', 'max-w-lg')).toBe('max-w-lg');
    expect(cn('max-w-lg', 'max-w-column')).toBe('max-w-column');
  });
});
