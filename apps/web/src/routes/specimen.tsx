import '@/components/i18n';

import { createFileRoute, notFound } from '@tanstack/react-router';

import { Specimen } from '@/features/specimen/Specimen';

/**
 * The theme specimen: every token and base component on one page, for design review. Development
 * only (a production build answers 404), and outside the signed-in frame so it needs no API.
 */
export const Route = createFileRoute('/specimen')({
  beforeLoad: () => {
    if (!import.meta.env.DEV) throw notFound();
  },
  component: Specimen,
});
