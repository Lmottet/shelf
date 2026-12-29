import '@/components/i18n';

import { createRootRouteWithContext, Outlet } from '@tanstack/react-router';

import { LargeProxy } from '@/capabilities/proxy-mascot/LargeProxy';
import { ErrorScreen } from '@/components/feedback/ErrorScreen';
import { NotFound } from '@/components/feedback/NotFound';
import { CenteredPage } from '@/components/layout/CenteredPage';
import type { RouterContext } from '@/router';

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
      <NotFound picture={<LargeProxy />} />
    </CenteredPage>
  ),
});
