import { useTranslation } from 'react-i18next';

import { Screen } from '@/components/ui/screen';
import { Text } from '@/components/ui/text';
import { ApiStatus } from '@/features/home/ApiStatus';

/** Placeholder home: who is signed in arrives with the Session (#55). */
export function HomeScreen() {
  const { t } = useTranslation('home');
  return (
    <Screen>
      <Text variant='h3'>{t('title')}</Text>
      <ApiStatus />
    </Screen>
  );
}
