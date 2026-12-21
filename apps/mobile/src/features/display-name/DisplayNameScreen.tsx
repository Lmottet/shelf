import { useState } from 'react';

import { useTranslation } from 'react-i18next';
import { View } from 'react-native';

import { displayNameMessageKey, errorMessageKey } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Screen } from '@/components/ui/screen';
import { Text } from '@/components/ui/text';
import { session, useSession, type DisplayNameRefusal } from '@/session';

/**
 * The display-name step: a User without one stays here until they choose one. Pre-filled with the
 * Google name; the Session checks it with the shared rules before sending it.
 */
export function DisplayNameScreen() {
  const { t } = useTranslation(['displayName', 'errors', 'home']);
  const googleName = useSession((s) => s.me?.google_name);
  const [name, setName] = useState(googleName ?? '');
  const [saving, setSaving] = useState(false);
  const [refusal, setRefusal] = useState<DisplayNameRefusal>();

  async function save() {
    if (saving) return;
    setSaving(true);
    setRefusal(undefined);
    try {
      // On success the root layout moves to home and this screen goes away.
      setRefusal(await session.getState().chooseDisplayName(name));
    } finally {
      setSaving(false);
    }
  }

  const message = refusal && ('reason' in refusal ? t(displayNameMessageKey(refusal.reason)) : t(errorMessageKey(refusal.error)));

  return (
    <Screen className='justify-center'>
      <View className='gap-2'>
        <Text variant='h3'>{t('title')}</Text>
        <Text variant='muted'>{t('description')}</Text>
      </View>
      <View className='gap-2'>
        <Text variant='small' nativeID='display-name-label'>
          {t('label')}
        </Text>
        <Input
          aria-labelledby='display-name-label'
          value={name}
          onChangeText={(text) => {
            setName(text);
            setRefusal(undefined);
          }}
          onSubmitEditing={() => void save()}
          autoCapitalize='words'
          autoComplete='name'
          returnKeyType='done'
          editable={!saving}
          className={refusal ? 'border-destructive' : undefined}
        />
        {message && (
          <Text className='text-sm text-destructive' role='alert'>
            {message}
          </Text>
        )}
      </View>
      <Button size='lg' disabled={saving} onPress={() => void save()}>
        <Text>{saving ? t('saving') : t('save')}</Text>
      </Button>
      <Button variant='ghost' onPress={() => void session.getState().signOut()}>
        <Text>{t('home:signOut')}</Text>
      </Button>
    </Screen>
  );
}
