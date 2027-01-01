import { useEffect, useRef, useState } from 'react';

import { X } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { isValidIsbn13 } from '@shelf/shared';

import { useBarcodeReader } from '@/capabilities/barcode-reader/context';
import type { CameraFailure, CameraSession } from '@/capabilities/barcode-reader/reader';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import { cn } from '@/utils/cn';

import { ScanCard } from './ScanCard';

/** How long the hint stays once the other barcode is out of sight, in milliseconds. */
const hintTime = 2500;

/** How long a book just scanned must be out of sight before it is read again, in milliseconds. */
const leavingTime = 1500;

interface ViewfinderProps {
  /** A book was read. Answers whether it is new to the scan list. */
  onRead: (isbn: string) => boolean;
  onDone: () => void;
  onRetry: () => void;
}

/** The camera, until it reads a book's barcode. A child of the dialog, so that the video is there. */
function Viewfinder({ onRead, onDone, onRetry }: Readonly<ViewfinderProps>) {
  const { t } = useTranslation('addBook');
  const reader = useBarcodeReader();
  const videoRef = useRef<HTMLVideoElement>(null);
  const sessionRef = useRef<CameraSession>(null);
  /** The book just dismissed, still perhaps in front of the camera. */
  const leftRef = useRef<{ isbn: string; seenAt: number }>(null);
  const readRef = useRef(onRead);
  const [isbn, setIsbn] = useState<string>();
  const [isRepeat, setIsRepeat] = useState(false);
  const [failure, setFailure] = useState<CameraFailure>();
  const [isHinted, setIsHinted] = useState(false);
  const [isReady, setIsReady] = useState(false);

  // Kept aside, so that a change to the list doesn't open the camera again.
  useEffect(() => {
    readRef.current = onRead;
  });

  useEffect(() => {
    const video = videoRef.current;
    if (!video) return;
    let hint: ReturnType<typeof setTimeout> | undefined;
    const session = reader.open(video, {
      onReady: () => {
        setIsReady(true);
      },
      onCode: (code) => {
        clearTimeout(hint);
        // Only what passes the rule for typed ISBNs gets further.
        if (!isValidIsbn13(code)) {
          setIsHinted(true);
          hint = setTimeout(() => {
            setIsHinted(false);
          }, hintTime);
          return;
        }
        const left = leftRef.current;
        if (left?.isbn === code && performance.now() - left.seenAt < leavingTime) {
          left.seenAt = performance.now();
          return;
        }
        session.pause();
        // Not every phone can.
        if ('vibrate' in navigator) navigator.vibrate(100);
        setIsHinted(false);
        setIsRepeat(!readRef.current(code));
        setIsbn(code);
      },
      onFailure: setFailure,
    });
    sessionRef.current = session;
    return () => {
      clearTimeout(hint);
      session.stop();
    };
  }, [reader]);

  // Once a book is read, losing the camera takes nothing from its card.
  if (failure && isbn === undefined) {
    return (
      <div className='flex flex-col items-start gap-3'>
        <ErrorAlert>{t(`scan.${failure}`)}</ErrorAlert>
        {failure === 'unloaded' ? (
          <Button variant='outline' className='h-11' onClick={onRetry}>
            {t('retry')}
          </Button>
        ) : null}
      </div>
    );
  }

  const scanMore = () => {
    // A camera lost behind the card is opened afresh.
    if (failure) {
      onRetry();
      return;
    }
    if (isbn !== undefined) leftRef.current = { isbn, seenAt: performance.now() };
    setIsbn(undefined);
    sessionRef.current?.resume();
  };

  return (
    <>
      <div className='relative shrink-0'>
        {/* Its height is set, so that nothing jumps when the picture arrives; a strip once a book is read, to leave its card room. */}
        <video
          ref={videoRef}
          muted
          playsInline
          aria-hidden
          className={cn('w-full rounded-lg bg-muted object-cover', isbn === undefined ? 'h-[40dvh] min-h-48' : 'h-32')}
        />
        {isReady ? null : <Loading className='absolute inset-0' />}
      </div>
      <p role='status' className='min-h-5 text-center text-sm text-muted-foreground'>
        {isHinted ? t('scan.notIsbn') : null}
      </p>
      {isbn === undefined ? null : (
        <>
          <div
            aria-hidden
            className='pointer-events-none fixed inset-0 animate-out bg-cover-ink/70 duration-150 ease-out fade-out-0 fill-mode-forwards motion-reduce:hidden'
          />
          <ScanCard isbn={isbn} isRepeat={isRepeat} onScanMore={scanMore} onDone={onDone} />
        </>
      )}
    </>
  );
}

/** The whole screen, for as long as it is rendered: closing it unmounts it, which turns the camera off. */
export function Scanner({ onRead, onClose }: Readonly<{ onRead: (isbn: string) => boolean; onClose: () => void }>) {
  const { t } = useTranslation('addBook');
  const [attempt, setAttempt] = useState(0);
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent className='top-0 left-0 flex h-dvh max-h-none max-w-full translate-x-0 translate-y-0 flex-col gap-3 overflow-y-auto rounded-none border-0 p-4 sm:max-w-full pointer-coarse:top-0'>
        <div className='flex items-center justify-between gap-4'>
          <DialogTitle>{t('scan.title')}</DialogTitle>
          <DialogClose asChild>
            <Button variant='ghost' size='icon' className='size-11' aria-label={t('close')}>
              <X aria-hidden />
            </Button>
          </DialogClose>
        </div>
        <DialogDescription>{t('scan.aim')}</DialogDescription>
        {/* Trying again is a new viewfinder, which opens the camera afresh. */}
        <Viewfinder
          key={attempt}
          onRead={onRead}
          onDone={onClose}
          onRetry={() => {
            setAttempt(attempt + 1);
          }}
        />
      </DialogContent>
    </Dialog>
  );
}
