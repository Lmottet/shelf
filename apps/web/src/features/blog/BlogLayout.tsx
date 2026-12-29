import type { ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import { blogListHref } from './links';

/** The blog's own frame, the same for everyone: its name, and a discreet way into the app. */
export function BlogLayout({ children }: Readonly<{ children: ReactNode }>) {
  const { t } = useTranslation(['blog', 'app']);
  return (
    <div className='blog mx-auto flex min-h-dvh w-full max-w-3xl flex-col px-4 sm:px-6'>
      <header className='flex items-center justify-between gap-4 border-b py-2'>
        <a href={blogListHref()} className='rounded-sm py-2 font-serif text-xl font-semibold tracking-tight focus-ring'>
          {t('app:appName')}
        </a>
        <a href='/login' className='rounded-sm py-3 text-sm font-medium text-muted-foreground focus-ring hover:text-foreground hover:underline'>
          {t('signIn')}
        </a>
      </header>
      <main className='flex-1 py-8 sm:py-10'>{children}</main>
    </div>
  );
}
