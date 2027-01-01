import { useRouteContext } from '@tanstack/react-router';

import { ChevronDown, LogOut } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { nameToShow } from '@shelf/shared';

import { LanguageSwitcher } from '@/components/base/LanguageSwitcher';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useSignOut } from '@/libs/session/use-sign-out';

/**
 * The header before there is a display name: no places, no "Add", and an account menu that only
 * says who is signed in and signs them out, for someone who picked the wrong Google account.
 */
export function SetupHeader() {
  const { t } = useTranslation();
  const signOut = useSignOut();
  const { me } = useRouteContext({ from: '/_authenticated' });
  const name = nameToShow(me);

  return (
    <header className='border-b'>
      <div className='mx-auto flex h-14 w-full max-w-column items-center gap-2 px-4 sm:px-6'>
        {/* Not a link: every page leads back here until there is a name. */}
        <span className='shrink-0 font-serif text-xl font-semibold'>{t('appName')}</span>
        <div className='ml-auto flex min-w-0 items-center gap-1'>
          <LanguageSwitcher />
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant='ghost' className='max-w-48 min-w-0 shrink max-sm:px-2' aria-label={t('frame.userMenu', { name })}>
                <span className='min-w-0 truncate'>{name}</span>
                <ChevronDown aria-hidden />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align='end' className='max-w-72 min-w-48'>
              <DropdownMenuLabel className='font-normal'>
                {me.google_name ? <span className='block truncate font-medium'>{me.google_name}</span> : null}
                <span className='block truncate text-xs text-muted-foreground'>{me.email}</span>
              </DropdownMenuLabel>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                disabled={signOut.isPending}
                onSelect={() => {
                  signOut.mutate();
                }}
              >
                <LogOut aria-hidden />
                {t('frame.signOut')}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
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
