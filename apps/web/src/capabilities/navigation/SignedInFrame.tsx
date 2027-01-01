import type { ReactNode } from 'react';

import { Outlet } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { BesideProvider } from '@/capabilities/navigation/beside/Beside';
import { FrameProxy } from '@/capabilities/proxy-mascot/FrameProxy';

import { AppHeader } from './AppHeader';

/** The frame around signed-in pages: the header, then the page. Below 1024 px the navigation is over the bottom of the screen, so the page keeps clear of it. */
export function SignedInFrame({ status }: Readonly<{ status?: ReactNode }>) {
  const { t } = useTranslation();
  return (
    <BesideProvider>
      <div className='flex min-h-svh flex-col'>
        <a
          href='#main'
          onClick={(event) => {
            // Following the address would add a history entry, one more "Back" from here.
            event.preventDefault();
            document.querySelector<HTMLElement>('#main')?.focus();
          }}
          className='sr-only rounded-lg bg-card text-sm font-medium outline-none focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:px-4 focus:py-2 focus-visible:ring-2 focus-visible:ring-ring'
        >
          {t('frame.skip')}
        </a>
        <AppHeader status={status} />
        <main
          id='main'
          tabIndex={-1}
          className='mx-auto flex w-full max-w-column flex-1 flex-col p-4 outline-none max-lg:pb-24 sm:p-6 sm:max-lg:pb-24'
        >
          {/* Takes what height there is, so that Proxy is at the foot of a short page. */}
          <div className='flex-1'>
            <Outlet />
          </div>
          <FrameProxy />
        </main>
      </div>
    </BesideProvider>
  );
}
