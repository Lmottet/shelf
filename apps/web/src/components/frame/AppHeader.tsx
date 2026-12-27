import { Link } from '@tanstack/react-router';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { ErrorAlert } from '@/components/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useSignOut } from '@/features/auth/use-sign-out';

import { AdminLink } from './AdminLink';
import { memberPlaces, PlacesNav } from './PlacesNav';
import { UserMenu } from './UserMenu';

/**
 * App name, the places (in this row from 1024 px only, see `PlacesNav`), then "Add", the Admin link
 * and the user menu, on one row down to 320 px: the user menu's name gives way first (truncated).
 * A failed sign-out shows under the row.
 */
export function AppHeader() {
  const { t } = useTranslation();
  const signOut = useSignOut();
  return (
    <header className='border-b'>
      <div className='mx-auto flex h-14 w-full max-w-5xl items-center gap-2 px-4 sm:px-6'>
        <Link
          to='/'
          className='focus-visible:ring-ring focus-visible:ring-offset-background shrink-0 rounded-sm font-serif text-xl font-semibold outline-none focus-visible:ring-2 focus-visible:ring-offset-2'
        >
          {t('appName')}
        </Link>
        <PlacesNav places={memberPlaces} />
        <div className='ml-auto flex min-w-0 items-center gap-1'>
          <Button asChild size='sm'>
            <Link to='/library/add'>
              <Plus aria-hidden />
              {t('frame.add')}
            </Link>
          </Button>
          <AdminLink />
          <UserMenu signOut={signOut} />
        </div>
      </div>
      {signOut.error ? (
        <div className='mx-auto w-full max-w-5xl px-4 pb-3 sm:px-6'>
          <ErrorAlert>{t('frame.signOutFailed')}</ErrorAlert>
        </div>
      ) : null}
    </header>
  );
}
