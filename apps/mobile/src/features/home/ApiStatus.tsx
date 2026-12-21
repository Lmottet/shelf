import { useQuery } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';
import { View } from 'react-native';

import { healthz } from '@shelf/contract';
import { errorMessageKey } from '@shelf/shared';

import { unwrap } from '@/api';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';

/** Whether the API answers `/healthz`: tells an outage from an app problem. */
export function ApiStatus() {
  const { t } = useTranslation(['home', 'errors']);
  const health = useQuery({
    // Local on purpose: only this app queries /healthz. @shelf/shared holds what both apps use
    // (ADR 0002); move the key there when the web app needs it too.
    queryKey: ['healthz'],
    queryFn: ({ signal }) => unwrap(healthz({ signal })),
    // Render's free tier wakes up slowly; one retry covers most cold starts.
    retry: 1,
  });

  return (
    <View className='gap-2 rounded-lg border border-border bg-card p-4'>
      <Text variant='large'>{t('api.title')}</Text>
      {health.isPending && <Text variant='muted'>{t('api.checking')}</Text>}
      {health.isSuccess && (
        <>
          <Text>{t('api.reachable')}</Text>
          <Text variant='muted'>{t('api.build', { sha: health.data.sha.slice(0, 7) })}</Text>
        </>
      )}
      {health.isError && (
        <>
          <Text className='text-destructive'>{t('api.unreachable')}</Text>
          <Text variant='muted'>{t(errorMessageKey(health.error))}</Text>
        </>
      )}
      {!health.isPending && (
        <Button variant='outline' disabled={health.isFetching} onPress={() => void health.refetch()}>
          <Text>{t('api.retry')}</Text>
        </Button>
      )}
    </View>
  );
}
