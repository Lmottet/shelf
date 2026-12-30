import { render, screen } from '@testing-library/react';
import { userEvent } from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { BarcodeReaderContext } from '@/capabilities/barcode-reader/context';
import { createI18n } from '@/libs/i18n';
import { fakeBarcodeReader } from '@/test/barcode-reader';

import '@/components/i18n';
import './i18n';

import { LazyScanner } from './LazyScanner';
import * as screenModule from './Scanner';

// The screen is rendered alone: a chunk that fails to load can't be provoked through the app.
function show(load: () => Promise<typeof screenModule>) {
  const i18n = createI18n();
  void i18n.changeLanguage('en');
  const phone = fakeBarcodeReader();
  render(
    <I18nextProvider i18n={i18n}>
      <BarcodeReaderContext value={phone.reader}>
        <LazyScanner load={load} onRead={() => true} onClose={() => undefined} />
      </BarcodeReaderContext>
    </I18nextProvider>,
  );
  return { ...phone, user: userEvent.setup() };
}

describe('the scanner screen, loaded on the first scan', () => {
  it('shows that it is loading, then opens the camera', async () => {
    const loaded = Promise.withResolvers<typeof screenModule>();
    const { camera } = show(() => loaded.promise);
    expect(screen.getByRole('status')).toHaveTextContent('Loading…');
    expect(camera.isOn).toBe(false);

    loaded.resolve(screenModule);

    await vi.waitFor(() => {
      expect(camera.isOn).toBe(true);
    });
  });

  it('says in place that it couldn’t load, and tries again', async () => {
    let isDown = true;
    const { camera, user } = show(() => (isDown ? Promise.reject(new TypeError('Failed to fetch')) : Promise.resolve(screenModule)));
    expect(await screen.findByRole('alert')).toHaveTextContent('Scanning couldn’t load.');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    isDown = false;
    await user.click(screen.getByRole('button', { name: 'Try again' }));

    await vi.waitFor(() => {
      expect(camera.isOn).toBe(true);
    });
  });
});
