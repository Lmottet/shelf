import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';
import { Screen } from '@/components/ui/screen';
import { Text } from '@/components/ui/text';
import { session } from '@/session';

/** Holding screen for a User without a display name; #56 builds the real step here. */
export function DisplayNameScreen() {
  const { t } = useTranslation(['displayName', 'home']);
  return (
    <Screen className='justify-center'>
      <Text variant='h3'>{t('title')}</Text>
      <Text variant='muted'>{t('pending')}</Text>
      <Button variant='outline' onPress={() => void session.getState().signOut()}>
        <Text>{t('home:signOut')}</Text>
      </Button>
    </Screen>
  );
}
