import { createMemoryHistory } from '@tanstack/react-router';

import { render } from '@testing-library/react';
import { userEvent } from '@testing-library/user-event';
import { vi } from 'vitest';

import { App } from '@/App';
import { BarcodeReaderContext } from '@/capabilities/barcode-reader/context';
import { cameraReader, type BarcodeReader } from '@/capabilities/barcode-reader/reader';
import { createI18n } from '@/libs/i18n';
import { createQueryClient } from '@/libs/query-client';
import { createAppRouter } from '@/router';

export interface RenderAppOptions {
  /** The browser's preferred languages, most preferred first (`navigator.languages`). */
  languages?: readonly string[];
  /** What the app scans with, in place of the camera jsdom does not have (`./barcode-reader`). */
  barcodeReader?: BarcodeReader;
}

/**
 * Renders the whole app at `path` as a browser would: the real route tree, query client and i18n,
 * with MSW (see `./server`, `./api`) as the API. Assert on what is on screen and on `router.state.location`.
 */
export function renderApp(path: string, { languages = ['fr-FR', 'fr'], barcodeReader = cameraReader }: RenderAppOptions = {}) {
  stubBrowserLanguages(languages);

  const queryClient = createQueryClient();
  const i18n = createI18n();
  const router = createAppRouter({ queryClient, i18n, history: createMemoryHistory({ initialEntries: [path] }) });
  const user = userEvent.setup();

  const result = render(
    <BarcodeReaderContext value={barcodeReader}>
      <App router={router} queryClient={queryClient} i18n={i18n} />
    </BarcodeReaderContext>,
  );
  return { ...result, router, queryClient, i18n, user };
}

// Restored after each test by `restoreMocks` (vite.config.ts).
function stubBrowserLanguages(languages: readonly string[]) {
  vi.spyOn(navigator, 'languages', 'get').mockReturnValue(languages);
  vi.spyOn(navigator, 'language', 'get').mockReturnValue(languages[0] ?? '');
}
