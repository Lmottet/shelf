import { describe, expect, it } from 'vitest';

import routesRs from '../../../api/src/auth/routes.rs?raw';
import { apiReturnPaths } from './return-path';

describe('apiReturnPaths', () => {
  it('is the API’s own list (RETURN_PATHS in apps/api/src/auth/routes.rs)', () => {
    const literal = /const RETURN_PATHS: \[&str; \d+\] = \[([^\]]*)\];/.exec(routesRs)?.[1];
    expect(literal, 'RETURN_PATHS not found in routes.rs').toBeDefined();
    const apiPaths = Array.from((literal ?? '').matchAll(/"([^"]*)"/g), ([, path]) => path);

    expect(apiPaths.length).toBeGreaterThan(0);
    expect(new Set(apiPaths)).toEqual(apiReturnPaths);
  });
});
