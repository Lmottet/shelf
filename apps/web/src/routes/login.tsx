import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod';

import { LoginPage } from '@/features/auth/LoginPage';
import { rememberReturnPath, safeReturnPath } from '@/lib/return-path';

const loginSearch = z.object({
  /** Where to go once signed in: a path on this origin. Anything else is dropped. */
  redirect: z.string().optional().transform(safeReturnPath).catch(undefined),
  /** Set by the API when sign-in failed: `1` refused, `unavailable` Google unreachable. */
  // The router reads `?error=1` as the number 1.
  error: z.coerce
    .string()
    .pipe(z.enum(['1', 'unavailable']))
    .optional()
    .catch(undefined),
});

export const Route = createFileRoute('/login')({
  validateSearch: loginSearch,
  beforeLoad: ({ search, preload }) => {
    // Kept in this tab for after Google, which only returns to a few exact paths.
    if (!preload && search.redirect !== undefined) rememberReturnPath(search.redirect);
  },
  component: LoginPage,
});
