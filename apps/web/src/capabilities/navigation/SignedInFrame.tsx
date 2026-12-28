import { Outlet } from '@tanstack/react-router';

import { BesideProvider } from '@/capabilities/navigation/beside/Beside';

import { AppHeader } from './AppHeader';

/** The frame around signed-in pages: the header, then the page. Below 1024 px the navigation is over the bottom of the screen, so the page keeps clear of it. */
export function SignedInFrame() {
  return (
    <div className='flex min-h-svh flex-col'>
      <AppHeader />
      <main id='main' className='mx-auto w-full max-w-5xl flex-1 p-4 max-lg:pb-24 sm:p-6 sm:max-lg:pb-24'>
        <BesideProvider>
          <Outlet />
        </BesideProvider>
      </main>
    </div>
  );
}
