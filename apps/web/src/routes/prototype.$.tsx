import { createFileRoute, notFound } from '@tanstack/react-router';

import { PrototypeNav } from '@/features/prototype-nav/PrototypeNav';

/** PROTOTYPE (wayfinder #309), throwaway: never merged. Development only, no API, no sign-in. */
export interface ProtoSearch {
  variant: 'A' | 'B' | 'C' | 'D';
  phone?: boolean;
  lang?: 'fr';
  with?: string;
}

export const Route = createFileRoute('/prototype/$')({
  validateSearch: (search: Record<string, unknown>): ProtoSearch => ({
    variant: search.variant === 'B' || search.variant === 'C' || search.variant === 'D' ? search.variant : 'A',
    phone: search.phone === true ? true : undefined,
    lang: search.lang === 'fr' ? 'fr' : undefined,
    with: typeof search.with === 'string' ? search.with : undefined,
  }),
  beforeLoad: () => {
    if (!import.meta.env.DEV) throw notFound();
  },
  component: PrototypeNav,
});
