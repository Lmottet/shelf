import { useId } from 'react';

import { useRouteContext } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { LanguageSwitcher } from '@/components/base/LanguageSwitcher';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { useSwitchLanguage } from '@/domain/me/use-switch-language';

/** The User's language, saved at once. A failed save shows here, the previous language back on screen. */
export function LanguageSection() {
  const { t } = useTranslation(['profile', 'app']);
  const headingId = useId();
  const { me } = useRouteContext({ from: '/_authenticated' });
  const switchLanguage = useSwitchLanguage(me);
  return (
    <section aria-labelledby={headingId} className='flex flex-col items-start gap-3'>
      <h2 id={headingId} className='text-lg font-semibold'>
        {t('language')}
      </h2>
      <LanguageSwitcher onChoose={switchLanguage.mutate} />
      {switchLanguage.error ? <ErrorAlert>{t('app:language.notSaved')}</ErrorAlert> : null}
    </section>
  );
}
