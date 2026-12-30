// Only ever reached through `import()` (./detector.ts): the decoder and its WebAssembly stay out of
// what a browser with its own detection fetches.

import { prepareZXingModule, purgeZXingModule, readBarcodes } from 'zxing-wasm/reader';
import wasmUrl from 'zxing-wasm/reader/zxing_reader.wasm?url';

import type { Detect } from './detector';

/** The package would otherwise fetch its WebAssembly from a CDN. */
const overrides = { locateFile: (path: string, prefix: string) => (path.endsWith('.wasm') ? wasmUrl : prefix + path) };

/** ZXing-C++, for browsers that read no EAN-13 themselves. Rejects if its WebAssembly doesn't load. */
export async function loadBundledDetector(): Promise<Detect> {
  try {
    await prepareZXingModule({ overrides, fireImmediately: true });
  } catch (error) {
    // The package keeps a failed load: forgotten, so that the next scan tries again.
    purgeZXingModule();
    throw error;
  }
  const canvas = document.createElement('canvas');
  const context = canvas.getContext('2d', { willReadFrequently: true });
  if (!context) throw new Error('No canvas to read a frame on.');

  return async (video) => {
    canvas.width = video.videoWidth;
    canvas.height = video.videoHeight;
    context.drawImage(video, 0, 0);
    // EAN-13 only: what a camera sees is anyone's input. Several, so a price sticker can't hide the ISBN.
    const found = await readBarcodes(context.getImageData(0, 0, canvas.width, canvas.height), { formats: ['EAN13'], maxNumberOfSymbols: 4 });
    return found.map((barcode) => barcode.text);
  };
}
