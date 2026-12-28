import { Link, useRouteContext } from '@tanstack/react-router';

import { ChevronDown, CircleUser, LogOut, Newspaper } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { nameToShow } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { useSignOut } from '@/features/auth/use-sign-out';

/** The signed-in User's name, opening a menu with the profile, the blog and sign-out. The header shows a sign-out failure. */
export function UserMenu({ signOut }: Readonly<{ signOut: ReturnType<typeof useSignOut> }>) {
  const { t } = useTranslation();
  const { me } = useRouteContext({ from: '/_authenticated' });
  const name = nameToShow(me);

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        {/* The one item of the header that shrinks: a long name is cut short, never pushed off screen. */}
        <Button variant='ghost' className='max-w-48 min-w-0 shrink max-sm:px-2' aria-label={t('frame.userMenu', { name })}>
          <span className='min-w-0 truncate'>{name}</span>
          <ChevronDown aria-hidden />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align='end' className='min-w-48'>
        <DropdownMenuLabel className='truncate font-normal'>
          <span className='block truncate font-medium'>{name}</span>
          <span className='text-muted-foreground block truncate text-xs'>{me.email}</span>
        </DropdownMenuLabel>
        <DropdownMenuSeparator />
        <DropdownMenuItem asChild>
          <Link to='/profile'>
            <CircleUser aria-hidden />
            {t('frame.profile')}
          </Link>
        </DropdownMenuItem>
        <DropdownMenuItem asChild>
          {/* A plain link: the blog is served outside this app (ADR 0013). */}
          <a href='/blog'>
            <Newspaper aria-hidden />
            {t('frame.blog')}
          </a>
        </DropdownMenuItem>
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
  );
}
