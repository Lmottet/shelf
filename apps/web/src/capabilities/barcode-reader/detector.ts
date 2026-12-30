import { reportError } from '@/libs/report';

/** The codes in the frame the video shows. */
export type Detect = (video: HTMLVideoElement) => Promise<string[]>;

/** The browser's own detection (Barcode Detection API), which TypeScript does not describe yet. */
interface NativeDetector {
  new (options: { formats: string[] }): { detect: (video: HTMLVideoElement) => Promise<{ rawValue: string }[]> };
  getSupportedFormats: () => Promise<string[]>;
}

const format = 'ean_13';

/** How many frames in a row the browser's detection may fail on before it is given up. */
const patience = 10;

/** Nothing here reads barcodes any more, and what would instead did not load. */
export class DetectorUnloaded extends Error {}

/** What reads barcodes here: the browser itself, or else the bundled decoder. */
export async function loadDetector(): Promise<Detect> {
  const native = await nativeDetector();
  return native ? orBundled(native) : bundledDetector();
}

/** The browser's detection, until it proves not to work: some claim EAN-13 and reject every frame. */
function orBundled(native: Detect): Detect {
  let failures = 0;
  let bundled: Detect | undefined;
  return async (video) => {
    if (bundled) return bundled(video);
    try {
      const codes = await native(video);
      failures = 0;
      return codes;
    } catch (error) {
      failures += 1;
      if (failures < patience) throw error;
      reportError(error);
      try {
        bundled = await bundledDetector();
      } catch (error_) {
        throw new DetectorUnloaded('The barcode decoder did not load.', { cause: error_ });
      }
      return bundled(video);
    }
  };
}

/** Null where the browser reads no EAN-13. */
async function nativeDetector(): Promise<Detect | null> {
  const { BarcodeDetector } = globalThis as { BarcodeDetector?: NativeDetector };
  if (!BarcodeDetector) return null;
  try {
    const formats = await BarcodeDetector.getSupportedFormats();
    if (!formats.includes(format)) return null;
  } catch {
    // One that can't say what it reads is not one to rely on.
    return null;
  }
  const detector = new BarcodeDetector({ formats: [format] });
  return async (video) => {
    const found = await detector.detect(video);
    return found.map((barcode) => barcode.rawValue);
  };
}

async function bundledDetector(): Promise<Detect> {
  // The folder rules can't see an `import()`, and this one stays in its own folder.
  // eslint-disable-next-line no-restricted-syntax -- a static import would fetch the decoder for everyone
  const { loadBundledDetector } = await import('./bundled-decoder');
  return loadBundledDetector();
}
