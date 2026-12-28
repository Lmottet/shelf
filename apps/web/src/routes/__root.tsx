import { createRootRouteWithContext, Outlet } from '@tanstack/react-router';

import { CenteredPage } from '@/components/CenteredPage';
import { ErrorScreen } from '@/components/ErrorScreen';
import { NotFound } from '@/components/NotFound';
import type { RouterContext } from '@/lib/router';

export const Route = createRootRouteWithContext<RouterContext>()({
  component: Outlet,
  // The root's own crash has no frame around it either.
  errorComponent: (props) => (
    <CenteredPage>
      <ErrorScreen {...props} />
    </CenteredPage>
  ),
  // Nothing matched at all: no frame around it, so it brings its own page. Deeper routes use the
  // router's default, inside the frame's <main>.
  notFoundComponent: () => (
    <CenteredPage>
      <NotFound />
    </CenteredPage>
  ),
});
