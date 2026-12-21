import { Outlet } from '@tanstack/react-router';

import { AppHeader } from './AppHeader';

/** The frame around signed-in pages: the header, then the page. */
export function SignedInFrame() {
  return (
    <div className='flex min-h-svh flex-col'>
      <AppHeader />
      <main id='main' className='mx-auto w-full max-w-5xl flex-1 p-4 sm:p-6'>
        <Outlet />
      </main>
    </div>
  );
}
