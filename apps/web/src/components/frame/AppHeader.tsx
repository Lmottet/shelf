import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { ErrorAlert } from '@/components/ErrorAlert';
import { LanguageSwitcher } from '@/components/LanguageSwitcher';
import { useSignOut } from '@/features/auth/use-sign-out';

import { AdminLink } from './AdminLink';
import { useSwitchLanguage } from './use-switch-language';
import { UserMenu } from './UserMenu';

/**
 * App name, then the Admin link, the language switcher and the user menu, on one row down to
 * 320 px: the user menu's name gives way first (truncated). A failed sign-out or language switch shows under the row.
 */
export function AppHeader() {
  const { t } = useTranslation();
  const signOut = useSignOut();
  const switchLanguage = useSwitchLanguage();
  return (
    <header className='border-b'>
      <div className='mx-auto flex h-14 w-full max-w-5xl items-center gap-2 px-4 sm:px-6'>
        <Link
          to='/'
          className='focus-visible:ring-ring focus-visible:ring-offset-background shrink-0 rounded-sm font-serif text-xl font-semibold outline-none focus-visible:ring-2 focus-visible:ring-offset-2'
        >
          {t('appName')}
        </Link>
        <nav aria-label={t('frame.navigation')} className='ml-auto flex min-w-0 items-center gap-1'>
          <AdminLink />
          <LanguageSwitcher onChoose={switchLanguage.mutate} />
          <UserMenu signOut={signOut} />
        </nav>
      </div>
      {signOut.error ? (
        <div className='mx-auto w-full max-w-5xl px-4 pb-3 sm:px-6'>
          <ErrorAlert>{t('frame.signOutFailed')}</ErrorAlert>
        </div>
      ) : null}
      {switchLanguage.error ? (
        <div className='mx-auto w-full max-w-5xl px-4 pb-3 sm:px-6'>
          <ErrorAlert>{t('language.notSaved')}</ErrorAlert>
        </div>
      ) : null}
    </header>
  );
}
