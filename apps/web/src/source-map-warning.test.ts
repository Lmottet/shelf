import { describe, expect, it, vi } from 'vitest';

import { warnOfFailedUpload } from './libs/source-map-warning.ts';

describe('a source map upload that fails', () => {
  it('is a warning of the deploy, on one line, and does not throw', () => {
    const log = vi.spyOn(console, 'log').mockImplementation(() => undefined);

    warnOfFailedUpload(new Error('503 from Sentry\nat upload 100%'));

    expect(log).toHaveBeenCalledWith(
      '::warning::Source maps not uploaded to Sentry: this release’s stacks stay minified. 503 from Sentry at upload 100%25',
    );
  });
});
