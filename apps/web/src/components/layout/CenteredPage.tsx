import type { ReactNode } from 'react';

import { LanguageSwitcher } from '@/components/base/LanguageSwitcher';

/**
 * A page outside the signed-in frame (/login, the display-name step, an unknown path): a narrow
 * centred column under the language switcher, since it may be the first screen a visitor sees.
 */
export function CenteredPage({ children }: Readonly<{ children: ReactNode }>) {
  return (
    <main id='main' className='mx-auto flex min-h-svh w-full max-w-sm flex-col justify-center gap-6 p-6'>
      <div className='flex justify-end'>
        <LanguageSwitcher />
      </div>
      {children}
    </main>
  );
}
