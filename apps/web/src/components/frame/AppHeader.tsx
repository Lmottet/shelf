import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { LanguageSwitcher } from '@/components/LanguageSwitcher';

import { AdminLink } from './AdminLink';
import { UserMenu } from './UserMenu';

/** App name, then the Admin link, the language switcher and the user menu. Each is its own component. */
export function AppHeader() {
  const { t } = useTranslation();
  return (
    <header className='border-b'>
      <div className='mx-auto flex h-14 w-full max-w-5xl items-center gap-2 px-4 sm:px-6'>
        <Link to='/' className='focus-visible:ring-ring/50 rounded-sm text-lg font-semibold outline-none focus-visible:ring-[3px]'>
          {t('appName')}
        </Link>
        <nav aria-label={t('frame.navigation')} className='ml-auto flex min-w-0 items-center gap-1'>
          <AdminLink />
          <LanguageSwitcher />
          <UserMenu />
        </nav>
      </div>
    </header>
  );
}
