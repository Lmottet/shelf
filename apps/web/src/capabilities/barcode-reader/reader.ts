import { reportError } from '@/libs/report';

import { DetectorUnloaded, loadDetector, type Detect } from './detector';

/**
 * `refused`: the person, or their browser, said no. `unloaded`: what reads the barcodes did not load,
 * and opening again fetches it again. `unavailable`: anything else.
 */
export type CameraFailure = 'refused' | 'unloaded' | 'unavailable';

export interface BarcodeListeners {
  /** The picture shows, and is being read. */
  onReady: () => void;
  /** Every code read, again and again while it stays in sight. */
  onCode: (code: string) => void;
  /** The camera is off and stays off. */
  onFailure: (reason: CameraFailure) => void;
}

export interface CameraSession {
  /** Freezes the picture and reads nothing until resumed. */
  pause: () => void;
  resume: () => void;
  /** Turns the camera off, even one still opening. */
  stop: () => void;
}

export interface BarcodeReader {
  /** Whether this browser can open a camera at all. */
  canOpen: () => boolean;
  /** Opens the rear camera into `video`. Listeners are only ever called later, never during this call. */
  open: (video: HTMLVideoElement, listeners: BarcodeListeners) => CameraSession;
}

/** Between two looks at the picture, in milliseconds. */
const interval = 150;

/** How many frames in a row may go unread before reading is given up. */
const unreadable = 30;

const turnOff = (stream: MediaStream) => {
  for (const track of stream.getTracks()) track.stop();
};

/** What a camera does when there is none to give, or another app holds it. */
const expected = new Set(['NotFoundError', 'NotReadableError', 'OverconstrainedError', 'AbortError']);

function open(video: HTMLVideoElement, { onReady, onCode, onFailure }: BarcodeListeners): CameraSession {
  let isStopped = false;
  let isPaused = false;
  let unread = 0;
  let stream: MediaStream | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  // Read through functions: they change while something is awaited.
  const isStoppedNow = () => isStopped;
  const isPausedNow = () => isPaused;

  const stop = () => {
    isStopped = true;
    clearTimeout(timer);
    if (stream) turnOff(stream);
    stream = undefined;
    video.srcObject = null;
  };

  const fail = (reason: CameraFailure) => {
    if (isStoppedNow()) return;
    stop();
    onFailure(reason);
  };

  /** A frame that can't be read is the next one's job, unless none can. */
  const missed = (error: unknown) => {
    unread += 1;
    const isUnloaded = error instanceof DetectorUnloaded;
    if (unread !== unreadable && !isUnloaded) return;
    if (!isStoppedNow()) reportError(error);
    fail(isUnloaded ? 'unloaded' : 'unavailable');
  };

  const look = async (detect: Detect) => {
    if (!isPausedNow() && video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
      try {
        const codes = await detect(video);
        unread = 0;
        for (const code of codes) {
          if (isStoppedNow() || isPausedNow()) break;
          onCode(code);
        }
      } catch (error) {
        missed(error);
      }
    }
    if (!isStoppedNow()) timer = setTimeout(() => void look(detect), interval);
  };

  const start = async () => {
    let detect: Detect;
    try {
      detect = await loadDetector();
    } catch (error) {
      if (!isStoppedNow()) reportError(error);
      fail('unloaded');
      return;
    }
    if (isStoppedNow()) return;
    const opened = await navigator.mediaDevices.getUserMedia({
      audio: false,
      video: { facingMode: { ideal: 'environment' }, width: { ideal: 1280 } },
    });
    if (isStoppedNow()) {
      turnOff(opened);
      return;
    }
    stream = opened;
    // Permission withdrawn, or the camera taken away.
    for (const track of opened.getVideoTracks()) {
      track.addEventListener('ended', () => {
        fail('unavailable');
      });
    }
    video.srcObject = opened;
    await video.play();
    if (isStoppedNow()) return;
    onReady();
    void look(detect);
  };

  void start().catch((error: unknown) => {
    const name = error instanceof DOMException ? error.name : undefined;
    if (name === 'NotAllowedError' || name === 'SecurityError') {
      fail('refused');
      return;
    }
    if (!isStoppedNow() && !expected.has(name ?? '')) reportError(error);
    fail('unavailable');
  });

  return {
    pause: () => {
      isPaused = true;
      video.pause();
    },
    resume: () => {
      isPaused = false;
      void video.play().catch(() => {
        fail('unavailable');
      });
    },
    stop,
  };
}

/** The device's camera. */
export const cameraReader: BarcodeReader = {
  // Absent outside a secure context.
  canOpen: () => 'mediaDevices' in navigator,
  open,
};
