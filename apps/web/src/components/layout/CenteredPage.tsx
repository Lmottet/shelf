import type { ReactNode } from 'react';

import { LanguageSwitcher } from '@/components/base/LanguageSwitcher';

/**
 * A page outside the signed-in frame (/login, the display-name step, an unknown path): a narrow
 * centred column under the language switcher, since it may be the first screen a visitor sees.
 * A page with a `header` of its own has the switcher there instead.
 */
export function CenteredPage({ header, children }: Readonly<{ header?: ReactNode; children: ReactNode }>) {
  return (
    <div className='flex min-h-svh flex-col'>
      {header}
      <main id='main' className='mx-auto flex w-full max-w-sm flex-1 flex-col justify-center gap-6 p-6'>
        {header === undefined ? (
          <div className='flex justify-end'>
            <LanguageSwitcher />
          </div>
        ) : null}
        {children}
      </main>
    </div>
  );
}
