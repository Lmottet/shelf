import { useRef, useState } from 'react';

import { useTranslation } from 'react-i18next';
import { View } from 'react-native';

import { languages, type Language } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { Text } from '@/components/ui/text';
import { switchLanguage } from '@/libs/session';

/** Lets the User pick French or English; the choice is saved to the User, so both apps follow it. */
export function LanguageSwitcher({ current }: Readonly<{ current: Language }>) {
  const { t } = useTranslation('home');
  const [failed, setFailed] = useState(false);
  const picks = useRef(0);

  async function pick(language: Language) {
    if (language === current) return;
    picks.current += 1;
    const thisPick = picks.current;
    setFailed(false);
    const saved = await switchLanguage(language);
    if (thisPick === picks.current) setFailed(!saved);
  }

  return (
    <View className='gap-2'>
      <Text variant='small'>{t('language.label')}</Text>
      <View className='flex-row gap-2' role='radiogroup' aria-label={t('language.label')}>
        {languages.map((language) => (
          <Button
            key={language}
            variant={language === current ? 'default' : 'outline'}
            role='radio'
            accessibilityState={{ checked: language === current }}
            onPress={() => void pick(language)}
          >
            <Text>{t(`language.names.${language}`)}</Text>
          </Button>
        ))}
      </View>
      {failed && (
        <Text className='text-sm text-destructive' role='alert'>
          {t('language.notSaved')}
        </Text>
      )}
    </View>
  );
}
