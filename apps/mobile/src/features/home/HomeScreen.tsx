import { useTranslation } from 'react-i18next';
import { View } from 'react-native';

import { isAdmin, nameToShow } from '@shelf/shared';

import { Screen } from '@/components/layout/Screen';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { ApiStatus } from '@/features/home/ApiStatus';
import { LanguageSwitcher } from '@/features/home/LanguageSwitcher';
import { signOut, useSession } from '@/libs/session';

/** Placeholder home: who is signed in, the language, whether the API answers, and sign-out. */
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
            <Badge variant='solid'>
              <Text>{t('domain:admin')}</Text>
            </Badge>
          )}
        </View>
      )}
      {me && <LanguageSwitcher current={me.language} />}
      <ApiStatus />
      <Button variant='outline' onPress={() => void signOut()}>
        <Text>{t('signOut')}</Text>
      </Button>
    </Screen>
  );
}
