import '@/components/i18n';
import '@/features/auth/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { z } from 'zod/mini';

import { LoginPage } from '@/features/auth/LoginPage';
import { forgetLinkRequest } from '@/libs/link-request';
import { forgetReturnPath, rememberReturnPath, safeReturnPath } from '@/utils/return-path';
import { lenient } from '@/utils/search-param';

const returnPath = z.transform((path: string | undefined) => safeReturnPath(path));
const redirectPath = z.pipe(z.optional(z.string()), returnPath);
// The router reads `?error=1` as the number 1.
const signInError = z.pipe(z.coerce.string(), z.enum(['1', 'unavailable']));

const loginSearch = z.object({
  /** Where to go once signed in: a path on this origin. Anything else is dropped. */
  redirect: z.catch(redirectPath, undefined),
  /** Set by the API when sign-in failed: `1` refused, `unavailable` Google unreachable. */
  error: lenient(signInError),
});

export const Route = createFileRoute('/login')({
  validateSearch: loginSearch,
  beforeLoad: ({ search, preload }) => {
    if (preload) return;
    // Kept in this tab for after Google, which only returns to a few exact paths.
    if (search.redirect !== undefined) rememberReturnPath(search.redirect);
    // A plain visit starts afresh: a path kept from an abandoned sign-in would send the User
    // somewhere stale later. The API's `?error=` return is the same attempt, so it keeps the path.
    else if (search.error === undefined) {
      forgetReturnPath();
      forgetLinkRequest();
    }
  },
  component: LoginPage,
});
