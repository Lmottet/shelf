import { useRouteContext } from '@tanstack/react-router';

import { ChevronDown, LogOut } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useSignOut } from '@/features/auth/use-sign-out';

/** The signed-in User's name, opening a menu with sign-out. */
export function UserMenu() {
  const { t } = useTranslation();
  const { me } = useRouteContext({ from: '/_authenticated' });
  const signOut = useSignOut();
  // A User without a display name yet (see #35) still needs a label.
  const name = me.display_name ?? me.google_name ?? me.email;

  return (
    <>
      {signOut.error ? (
        <p role='alert' className='text-destructive text-sm'>
          {t('frame.signOutFailed')}
        </p>
      ) : null}
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant='ghost' className='max-w-48' aria-label={t('frame.userMenu', { name })}>
            <span className='truncate'>{name}</span>
            <ChevronDown aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align='end' className='min-w-48'>
          <DropdownMenuLabel className='truncate font-normal'>
            <span className='block truncate font-medium'>{name}</span>
            <span className='text-muted-foreground block truncate text-xs'>{me.email}</span>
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
    </>
  );
}
