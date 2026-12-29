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
      <h2 id={headingId} className='font-serif text-2xl font-semibold tracking-tight'>
        {t('language')}
      </h2>
      {/* The ghost button’s padding, taken back so that it lines up with the headings. */}
      <div className='-ml-3 max-sm:-ml-2'>
        <LanguageSwitcher isNamed onChoose={switchLanguage.mutate} />
      </div>
      {switchLanguage.error ? <ErrorAlert>{t('app:language.notSaved')}</ErrorAlert> : null}
    </section>
  );
}
