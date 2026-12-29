import { useSearch } from '@tanstack/react-router';

import { z } from 'zod/mini';

/** What the person came to add: `?as=`, carried across the two pages that add. Owned when not said. */
export const intentParam = z.catch(z.optional(z.enum(['wishlist', 'borrowed'])), undefined);

export function useIntent() {
  return useSearch({ strict: false, select: (search) => ('as' in search ? search.as : undefined) });
}
