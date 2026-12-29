import '@/components/i18n';

import { createFileRoute, notFound, Outlet } from '@tanstack/react-router';

import { isAdmin } from '@shelf/shared';

import { LargeProxy } from '@/capabilities/proxy-mascot/LargeProxy';
import { NotFound } from '@/components/feedback/NotFound';

/**
 * Admin mode: the Admin pages, for Admins only (from `/me`). To everyone else each address under it
 * is a wrong one. This only spares them pages they can't use; the API's own 403 is the protection.
 */
export const Route = createFileRoute('/_authenticated/_frame/admin')({
  beforeLoad: ({ context }) => {
    if (!isAdmin(context.me)) throw notFound();
  },
  component: Outlet,
  // Here, so that it takes this route’s place in the frame. Without it the frame’s own would take
  // the whole frame’s place.
  notFoundComponent: () => <NotFound picture={<LargeProxy />} />,
});
