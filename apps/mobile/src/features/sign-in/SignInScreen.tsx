import { useTranslation } from 'react-i18next';
import { View } from 'react-native';

import { Button } from '@/components/ui/button';
import { Screen } from '@/components/ui/screen';
import { Text } from '@/components/ui/text';
import { session, useSession } from '@/session';

/** Google sign-in. A cancelled picker shows nothing: cancelling is harmless. */
export function SignInScreen() {
  const { t } = useTranslation('signIn');
  const signingIn = useSession((s) => s.signingIn);
  const error = useSession((s) => s.error);
  const notice = useSession((s) => s.notice);

  return (
    <Screen className='justify-center'>
      <View className='gap-2'>
        <Text variant='h1' className='text-center'>
          {t('title')}
        </Text>
        <Text variant='lead' className='text-center'>
          {t('tagline')}
        </Text>
      </View>
      {notice === 'sessionEnded' && <Text className='text-center'>{t('notice.sessionEnded')}</Text>}
      {error && error !== 'cancelled' && (
        <Text className='text-center text-destructive' role='alert'>
          {t(`error.${error}`)}
        </Text>
      )}
      <Button size='lg' disabled={signingIn} onPress={() => void session.getState().signIn()}>
        <Text>{signingIn ? t('signingIn') : t('signIn')}</Text>
      </Button>
    </Screen>
  );
}
