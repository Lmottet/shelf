import { useEffect, useState, type ComponentProps } from 'react';

import { useTranslation } from 'react-i18next';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { reportError } from '@/libs/report';

import type { Scanner } from './Scanner';

interface ScannerModule {
  Scanner: typeof Scanner;
}

// The one `import()` outside a capability: the scanner screen is for phones that press Scan, and
// nobody else should fetch it. The folder rules can't see it, and it stays inside this folder.
// eslint-disable-next-line no-restricted-syntax -- a static import would fetch the screen for everyone
const loadScanner = () => import('./Scanner');

type LazyScannerProps = ComponentProps<typeof Scanner> & {
  /** Fetches the screen. A test passes one that fails. */
  load?: () => Promise<ScannerModule>;
};

/** The scanner screen, fetched when first asked for. Until it is there, typing goes on. */
export function LazyScanner({ load = loadScanner, ...props }: Readonly<LazyScannerProps>) {
  const { t } = useTranslation('addBook');
  const [loaded, setLoaded] = useState<ScannerModule>();
  const [hasFailed, setHasFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let isGone = false;
    const fetchScreen = async () => {
      try {
        const module = await load();
        if (!isGone) setLoaded(module);
      } catch (error) {
        if (isGone) return;
        reportError(error);
        setHasFailed(true);
      }
    };
    void fetchScreen();
    return () => {
      isGone = true;
    };
  }, [load, attempt]);

  if (loaded) return <loaded.Scanner {...props} />;
  if (!hasFailed) return <Loading />;
  return (
    <div className='flex flex-col items-start gap-3'>
      <ErrorAlert>{t('scan.unloaded')}</ErrorAlert>
      <Button
        variant='outline'
        className='max-sm:h-11'
        onClick={() => {
          setHasFailed(false);
          setAttempt(attempt + 1);
        }}
      >
        {t('retry')}
      </Button>
    </div>
  );
}
