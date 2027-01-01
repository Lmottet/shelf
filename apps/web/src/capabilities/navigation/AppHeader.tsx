import type { ReactNode } from 'react';

import { Link, useRouteContext, useRouterState } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { isAdmin } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { useSignOut } from '@/libs/session/use-sign-out';

import { adminPlaces, memberPlaces, PlacesNav } from './PlacesNav';
import { UserMenu } from './UserMenu';

/**
 * App name, the places (in this row from 1024 px only, see `PlacesNav`), then the user menu, on
 * one row down to 320 px: the user menu's name gives way first (truncated).
 * A failed sign-out shows under the row.
 *
 * The address decides the places: under `/admin` an Admin gets Admin mode's.
 */
export function AppHeader({ status }: Readonly<{ status?: ReactNode }>) {
  const { t } = useTranslation();
  const signOut = useSignOut();
  const { me } = useRouteContext({ from: '/_authenticated' });
  const isAdminAddress = useRouterState({ select: ({ location }) => /^\/admin(\/|$)/.test(location.pathname) });
  // Not the address alone: to anyone else it is a wrong one.
  const isAdminMode = isAdminAddress && isAdmin(me);
  return (
    <header className='border-b'>
      <div className='mx-auto flex h-14 w-full max-w-column items-center gap-2 px-4 sm:px-6'>
        {/* The name and the places share a text baseline: their sizes differ, so centring each one leaves the name low. */}
        <div className='flex shrink-0 items-baseline gap-2'>
          <Link
            to='/'
            className='shrink-0 rounded-sm font-serif text-xl font-semibold focus-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background'
          >
            {t('appName')}
          </Link>
          <PlacesNav places={isAdminMode ? adminPlaces : memberPlaces} />
        </div>
        <div className='ml-auto flex min-w-0 items-center gap-1'>
          {status}
          <UserMenu signOut={signOut} />
        </div>
      </div>
      {signOut.error ? (
        <div className='mx-auto w-full max-w-column px-4 pb-3 sm:px-6'>
          <ErrorAlert>{t('frame.signOutFailed')}</ErrorAlert>
        </div>
      ) : null}
    </header>
  );
}
