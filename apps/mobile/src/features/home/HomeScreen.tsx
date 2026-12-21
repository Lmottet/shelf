import { useTranslation } from 'react-i18next';
import { View } from 'react-native';

import { isAdmin, nameToShow } from '@shelf/shared';

import { Screen } from '@/components/Screen';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { ApiStatus } from '@/features/home/ApiStatus';
import { signOut, useSession } from '@/session';

/** Placeholder home: who is signed in, whether the API answers, and sign-out. */
export function HomeScreen() {
  const { t } = useTranslation(['home', 'domain']);
  const me = useSession((s) => s.me);

  return (
    <Screen>
      <Text variant='h3'>{t('title')}</Text>
      {me && (
        <View className='flex-row flex-wrap items-center gap-2'>
          <Text>{t('signedInAs', { name: nameToShow(me) })}</Text>
          {isAdmin(me) && (
            <View className='rounded-full bg-primary px-2.5 py-0.5'>
              <Text className='text-xs font-semibold text-primary-foreground'>{t('domain:admin')}</Text>
            </View>
          )}
        </View>
      )}
      <ApiStatus />
      <Button variant='outline' onPress={() => void signOut()}>
        <Text>{t('signOut')}</Text>
      </Button>
    </Screen>
  );
}
