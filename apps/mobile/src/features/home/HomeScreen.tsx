import { useTranslation } from 'react-i18next';
import { View } from 'react-native';

import { isAdmin } from '@shelf/shared';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Screen } from '@/components/ui/screen';
import { Text } from '@/components/ui/text';
import { ApiStatus } from '@/features/home/ApiStatus';
import { session, useSession } from '@/session';

/** Placeholder home: who is signed in, whether the API answers, and sign-out. */
export function HomeScreen() {
  const { t } = useTranslation(['home', 'domain']);
  const me = useSession((s) => s.me);

  return (
    <Screen>
      <Text variant='h3'>{t('title')}</Text>
      {me && (
        <View className='flex-row flex-wrap items-center gap-2'>
          <Text>{t('signedInAs', { name: me.display_name })}</Text>
          {isAdmin(me) && (
            <Badge variant='solid'>
              <Text>{t('domain:admin')}</Text>
            </Badge>
          )}
        </View>
      )}
      <ApiStatus />
      <Button variant='outline' onPress={() => void session.getState().signOut()}>
        <Text>{t('signOut')}</Text>
      </Button>
    </Screen>
  );
}
