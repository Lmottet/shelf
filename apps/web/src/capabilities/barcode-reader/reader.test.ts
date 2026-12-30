import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { cameraReader } from './reader';

// The library, not a module of the app: jsdom can neither run its WebAssembly nor draw a frame.
const decoder = vi.hoisted(() => ({
  prepareZXingModule: vi.fn(() => Promise.resolve()),
  purgeZXingModule: vi.fn(),
  readBarcodes: vi.fn<() => Promise<{ text: string }[]>>(),
}));
vi.mock('zxing-wasm/reader', () => decoder);

/** What the camera gives: one track, and whether it was stopped. */
function aStream() {
  const track = Object.assign(new EventTarget(), { stop: vi.fn() });
  const stream = { getTracks: () => [track], getVideoTracks: () => [track] };
  return { track, stream };
}

/** The browser's own detection, seeing `codes` in every frame. */
function aBrowserThatReads(formats: string[], codes: string[] = []) {
  vi.stubGlobal(
    'BarcodeDetector',
    class {
      static readonly getSupportedFormats = () => Promise.resolve(formats);
      detect = () => Promise.resolve(codes.map((rawValue) => ({ rawValue })));
    },
  );
}

/** Claims EAN-13, then rejects `times` frames before reading. */
function aBrowserThatFails(times: number) {
  let frames = 0;
  vi.stubGlobal(
    'BarcodeDetector',
    class {
      static readonly getSupportedFormats = () => Promise.resolve(['ean_13']);
      detect = () => {
        frames += 1;
        return frames > times ? Promise.resolve([{ rawValue: '9780441478125' }]) : Promise.reject(new Error('no detection service'));
      };
    },
  );
}

const getUserMedia = vi.fn<(constraints: MediaStreamConstraints) => Promise<unknown>>();

beforeEach(() => {
  getUserMedia.mockReset();
  decoder.prepareZXingModule.mockReset().mockResolvedValue();
  decoder.readBarcodes.mockReset();
  decoder.purgeZXingModule.mockReset();
  Object.defineProperty(navigator, 'mediaDevices', { value: { getUserMedia }, configurable: true });
});

afterEach(() => {
  Reflect.deleteProperty(navigator, 'mediaDevices');
  vi.unstubAllGlobals();
});

function aVideo() {
  const video = document.createElement('video');
  vi.spyOn(video, 'play').mockResolvedValue();
  vi.spyOn(video, 'pause').mockImplementation(() => undefined);
  Object.defineProperty(video, 'readyState', { value: HTMLMediaElement.HAVE_ENOUGH_DATA });
  return video;
}

function open() {
  const video = aVideo();
  const onCode = vi.fn<(code: string) => void>();
  const onFailure = vi.fn<(reason: string) => void>();
  const onReady = vi.fn<() => void>();
  return { video, onReady, onCode, onFailure, session: cameraReader.open(video, { onReady, onCode, onFailure }) };
}

describe('the camera reading barcodes', () => {
  it('films with the rear camera, without sound, and reports what it reads', async () => {
    aBrowserThatReads(['ean_13'], ['9780441478125']);
    const { stream } = aStream();
    getUserMedia.mockResolvedValue(stream);
    const { video, onCode, session } = open();

    await vi.waitFor(() => {
      expect(onCode).toHaveBeenCalledWith('9780441478125');
    });
    expect(getUserMedia).toHaveBeenCalledWith({ audio: false, video: { facingMode: { ideal: 'environment' }, width: { ideal: 1280 } } });
    expect(video.srcObject).toBe(stream);
    session.stop();
  });

  it('reads nothing while paused, and goes on when resumed', async () => {
    aBrowserThatReads(['ean_13'], ['9780441478125']);
    getUserMedia.mockResolvedValue(aStream().stream);
    const { onCode, session } = open();
    onCode.mockImplementation(() => {
      session.pause();
    });

    await vi.waitFor(() => {
      expect(onCode).toHaveBeenCalledTimes(1);
    });
    await new Promise((resolve) => setTimeout(resolve, 500));
    expect(onCode).toHaveBeenCalledTimes(1);

    session.resume();
    await vi.waitFor(() => {
      expect(onCode).toHaveBeenCalledTimes(2);
    });
    session.stop();
  });

  it('turns the camera off when stopped', async () => {
    aBrowserThatReads(['ean_13']);
    const { track, stream } = aStream();
    getUserMedia.mockResolvedValue(stream);
    const { video, session } = open();
    await vi.waitFor(() => {
      expect(video.srcObject).toBe(stream);
    });

    session.stop();

    expect(track.stop).toHaveBeenCalled();
    expect(video.srcObject).toBeNull();
  });

  it('turns off a camera that only opens once the scanner is closed', async () => {
    aBrowserThatReads(['ean_13']);
    const { track, stream } = aStream();
    const answer = Promise.withResolvers<unknown>();
    getUserMedia.mockReturnValue(answer.promise);
    const { video, session } = open();
    await vi.waitFor(() => {
      expect(getUserMedia).toHaveBeenCalled();
    });

    session.stop();
    answer.resolve(stream);

    await vi.waitFor(() => {
      expect(track.stop).toHaveBeenCalled();
    });
    expect(video.srcObject).not.toBe(stream);
  });

  it.each([
    ['NotAllowedError', 'refused'],
    ['NotFoundError', 'unavailable'],
    ['NotReadableError', 'unavailable'],
  ])('says after a %s that the camera is %s', async (name, reason) => {
    aBrowserThatReads(['ean_13']);
    getUserMedia.mockRejectedValue(new DOMException('no', name));
    const { onFailure } = open();
    await vi.waitFor(() => {
      expect(onFailure).toHaveBeenCalledWith(reason);
    });
  });

  it('never loads the bundled decoder where the browser reads EAN-13 itself', async () => {
    aBrowserThatReads(['ean_13'], ['9780441478125']);
    getUserMedia.mockResolvedValue(aStream().stream);
    const { onCode, session } = open();
    await vi.waitFor(() => {
      expect(onCode).toHaveBeenCalled();
    });
    expect(decoder.prepareZXingModule).not.toHaveBeenCalled();
    session.stop();
  });

  it.each([
    ['reads no barcode itself', () => undefined],
    [
      'reads only other codes',
      () => {
        aBrowserThatReads(['qr_code']);
      },
    ],
  ])('reads with the bundled decoder, for EAN-13 alone, where the browser %s', async (_case, browser) => {
    browser();
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({
      drawImage: () => undefined,
      getImageData: () => ({}),
    } as unknown as CanvasRenderingContext2D);
    decoder.readBarcodes.mockResolvedValue([{ text: '9780441478125' }]);
    getUserMedia.mockResolvedValue(aStream().stream);
    const { onCode, session } = open();

    await vi.waitFor(() => {
      expect(onCode).toHaveBeenCalledWith('9780441478125');
    });
    expect(decoder.readBarcodes).toHaveBeenCalledWith({}, { formats: ['EAN13'], maxNumberOfSymbols: 4 });
    session.stop();
  });

  it('says the picture is there only once the camera shows it', async () => {
    aBrowserThatReads(['ean_13']);
    const answer = Promise.withResolvers<unknown>();
    getUserMedia.mockReturnValue(answer.promise);
    const { onReady, session } = open();
    await vi.waitFor(() => {
      expect(getUserMedia).toHaveBeenCalled();
    });
    expect(onReady).not.toHaveBeenCalled();

    answer.resolve(aStream().stream);

    await vi.waitFor(() => {
      expect(onReady).toHaveBeenCalledTimes(1);
    });
    session.stop();
  });

  it('asks for no camera when the decoder does not load, and loads it again next time', async () => {
    decoder.prepareZXingModule.mockRejectedValueOnce(new Error('offline'));
    const first = open();
    await vi.waitFor(() => {
      expect(first.onFailure).toHaveBeenCalledWith('unloaded');
    });
    expect(getUserMedia).not.toHaveBeenCalled();
    expect(decoder.purgeZXingModule).toHaveBeenCalled();

    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({} as CanvasRenderingContext2D);
    getUserMedia.mockResolvedValue(aStream().stream);
    const again = open();
    await vi.waitFor(() => {
      expect(again.onReady).toHaveBeenCalled();
    });
    expect(decoder.prepareZXingModule).toHaveBeenCalledTimes(2);
    again.session.stop();
  });

  describe('where the browser’s own detection fails', () => {
    beforeEach(() => {
      vi.useFakeTimers();
      vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({
        drawImage: () => undefined,
        getImageData: () => ({}),
      } as unknown as CanvasRenderingContext2D);
      getUserMedia.mockResolvedValue(aStream().stream);
    });

    afterEach(() => {
      vi.useRealTimers();
    });

    it('goes on with it after a frame or two it can’t read', async () => {
      aBrowserThatFails(2);
      const { onCode, onFailure, session } = open();
      await vi.advanceTimersByTimeAsync(5000);
      expect(onCode).toHaveBeenCalledWith('9780441478125');
      expect(decoder.prepareZXingModule).not.toHaveBeenCalled();
      expect(onFailure).not.toHaveBeenCalled();
      session.stop();
    });

    it('reads with the bundled decoder once it keeps failing', async () => {
      aBrowserThatFails(Infinity);
      decoder.readBarcodes.mockResolvedValue([{ text: '9780306406157' }]);
      const { onCode, onFailure, session } = open();
      await vi.advanceTimersByTimeAsync(5000);
      expect(onCode).toHaveBeenCalledWith('9780306406157');
      expect(onFailure).not.toHaveBeenCalled();
      session.stop();
    });

    it('says the camera is unavailable when the bundled decoder keeps failing too', async () => {
      aBrowserThatFails(Infinity);
      decoder.readBarcodes.mockRejectedValue(new Error('broken'));
      const { onFailure } = open();
      await vi.advanceTimersByTimeAsync(10_000);
      expect(onFailure).toHaveBeenCalledExactlyOnceWith('unavailable');
    });

    it('says scanning couldn’t load when the bundled decoder doesn’t either', async () => {
      aBrowserThatFails(Infinity);
      decoder.prepareZXingModule.mockRejectedValue(new Error('offline'));
      const { onFailure } = open();
      await vi.advanceTimersByTimeAsync(5000);
      expect(onFailure).toHaveBeenCalledExactlyOnceWith('unloaded');
    });
  });
});
