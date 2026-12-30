import { act, screen } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { expect, vi } from 'vitest';

import type { BarcodeListeners, BarcodeReader, CameraFailure } from '@/capabilities/barcode-reader/reader';

/** A camera a test drives: it says what the app did with it, and shows it barcodes. */
export function fakeBarcodeReader() {
  let listeners: BarcodeListeners | undefined;
  const camera = { isOn: false, isPaused: false, opened: 0 };

  const reader: BarcodeReader = {
    canOpen: () => true,
    open: (_video, asked) => {
      listeners = asked;
      camera.isOn = true;
      camera.opened += 1;
      camera.isPaused = false;
      return {
        pause: () => {
          camera.isPaused = true;
        },
        resume: () => {
          camera.isPaused = false;
        },
        stop: () => {
          camera.isOn = false;
        },
      };
    },
  };

  return {
    reader,
    camera,
    /** Presses Scan, and waits for the camera: the scanner screen is fetched on the first press. */
    open: async (user: UserEvent) => {
      await user.click(await screen.findByRole('button', { name: 'Scan' }));
      await vi.waitFor(() => {
        expect(camera.isOn).toBe(true);
      });
    },
    /** The picture shows: the camera has started. */
    start: () => {
      act(() => listeners?.onReady());
    },
    /** A barcode comes into sight. */
    read: (code: string) => {
      act(() => {
        if (!camera.isOn || camera.isPaused) return;
        listeners?.onReady();
        listeners?.onCode(code);
      });
    },
    fail: (reason: CameraFailure) => {
      act(() => {
        camera.isOn = false;
        listeners?.onFailure(reason);
      });
    },
  };
}
