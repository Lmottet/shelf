import { useEffect } from 'react';

import type { ErrorBoundaryProps } from 'expo-router';
import { useTranslation } from 'react-i18next';

import { Screen } from '@/components/layout/Screen';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { queryClient } from '@/libs/query-client';
import { reporting } from '@/libs/report';

/**
 * A screen that crashed while drawing: it says so, offers to try again, and reports it. React Native
 * takes such a crash past the global handler Sentry listens to, so only this reports it.
 */
export function CrashScreen({ error, retry }: Readonly<ErrorBoundaryProps>) {
  const { t } = useTranslation('crash');

  useEffect(() => {
    reporting.reportError(error);
  }, [error]);

  const tryAgain = async () => {
    // What the screen crashed on may be an answer in the cache: ask again before drawing it.
    await queryClient.resetQueries();
    await retry();
  };

  return (
    <Screen className='items-center justify-center'>
      <Text variant='h3'>{t('title')}</Text>
      <Text variant='muted'>{t('description')}</Text>
      <Button onPress={() => void tryAgain()}>
        <Text>{t('retry')}</Text>
      </Button>
    </Screen>
  );
}
