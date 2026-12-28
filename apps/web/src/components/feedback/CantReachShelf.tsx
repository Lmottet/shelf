import { useCallback, useEffect, useState } from 'react';

import { useQueryClient } from '@tanstack/react-query';
import { useRouter, type ErrorComponentProps } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { healthz } from '@shelf/contract';

import { CenteredPage } from '@/components/layout/CenteredPage';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { Button } from '@/components/ui/button';
import { unwrap } from '@/libs/api';
import { canTellWhoIsSignedIn, ShelfUnreachableError } from '@/libs/session/session';

const healthCheckEveryMs = 10_000;

/**
 * The `errorComponent` of a route that runs the signed-in guard. Errors of the pages below it end
 * up here too: they are thrown on.
 */
export function GuardError({ error }: Readonly<ErrorComponentProps>) {
  if (!(error instanceof ShelfUnreachableError)) throw error;
  return <CantReachShelf />;
}

/**
 * Shown at the address asked for. While it is up, asks `GET /healthz` at intervals and, when that
 * answers, retries by itself. It stays until the API can say who is signed in.
 */
function CantReachShelf() {
  const { t } = useTranslation();
  useDocumentTitle(t('cantReach.title'));
  const router = useRouter();
  const queryClient = useQueryClient();
  const [isRetrying, setIsRetrying] = useState(false);

  const retry = useCallback(async () => {
    // Only then: running the guard again any sooner would take this screen down while it loads.
    if (await canTellWhoIsSignedIn(queryClient)) await router.invalidate();
  }, [queryClient, router]);

  useEffect(() => {
    const unmounted = new AbortController();
    let timer: ReturnType<typeof setTimeout>;
    // One check after the other, the first after a wait: `/healthz` can answer while `/me` fails.
    const checkLater = () => {
      timer = setTimeout(() => void check(), healthCheckEveryMs);
    };
    const check = async () => {
      try {
        await unwrap(healthz({ signal: unmounted.signal }));
        await retry();
      } catch {
        // The API is not there yet.
      }
      if (!unmounted.signal.aborted) checkLater();
    };
    checkLater();
    return () => {
      unmounted.abort();
      clearTimeout(timer);
    };
  }, [retry]);

  return (
    <CenteredPage>
      <div className='flex flex-col gap-2'>
        <h1 className='text-2xl font-semibold'>{t('cantReach.title')}</h1>
        <p className='text-muted-foreground'>{t('cantReach.description')}</p>
      </div>
      <Button
        size='lg'
        disabled={isRetrying}
        onClick={() => {
          setIsRetrying(true);
          void retry().finally(() => {
            setIsRetrying(false);
          });
        }}
      >
        {t('cantReach.retry')}
      </Button>
    </CenteredPage>
  );
}
