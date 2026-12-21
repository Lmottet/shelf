import { QueryClientProvider, type QueryClient } from '@tanstack/react-query';
import { RouterProvider } from '@tanstack/react-router';

import type { i18n } from 'i18next';
import { I18nextProvider } from 'react-i18next';

import type { createAppRouter } from '@/lib/router';

interface AppProps {
  router: ReturnType<typeof createAppRouter>;
  queryClient: QueryClient;
  i18n: i18n;
}

/** The whole app. Main.tsx and the test harness (src/test/render-app.tsx) both render it. */
export function App({ router, queryClient, i18n }: Readonly<AppProps>) {
  return (
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={queryClient}>
        <RouterProvider router={router} />
      </QueryClientProvider>
    </I18nextProvider>
  );
}
