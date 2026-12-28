import { createContext, use, useEffect, useMemo, useState, type ReactNode } from 'react';

import { useRouterState } from '@tanstack/react-router';

/** The list a book was opened from, to be kept beside it. */
export interface Beside {
  list: 'library' | 'wishlist';
  /** The items as the list showed them, in order. */
  ids: string[];
}

const BesideContext = createContext<{ beside: Beside | null; keep: (beside: Beside) => void }>({ beside: null, keep: () => undefined });

/**
 * Kept in memory alone, so that a reload or a direct link shows a book by itself; dropped on
 * leaving the books.
 */
export function BesideProvider({ children }: Readonly<{ children: ReactNode }>) {
  const [beside, setBeside] = useState<Beside | null>(null);
  const pathname = useRouterState({ select: ({ location }) => location.pathname });

  useEffect(() => {
    if (!pathname.startsWith('/books/')) setBeside(null);
  }, [pathname]);

  const value = useMemo(() => ({ beside, keep: setBeside }), [beside]);
  return <BesideContext value={value}>{children}</BesideContext>;
}

export const useBeside = () => use(BesideContext);
