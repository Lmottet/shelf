import { useQuery } from '@tanstack/react-query';
import { getRouteApi, Navigate } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { LanguageSwitcher } from '@/components/LanguageSwitcher';
import { Button } from '@/components/ui/button';
import { env } from '@/lib/env';
import { meQuery } from '@/lib/me';
import { apiReturnPath } from '@/lib/return-path';

const route = getRouteApi('/login');

/** The sign-in page: one Google button, and why the last attempt failed, if it did. */
export function LoginPage() {
  const { t } = useTranslation();
  const { redirect, error } = route.useSearch();
  // Shown at once; a User who is already signed in moves on as soon as the API answers.
  const signedIn = useQuery({ ...meQuery, retry: false, retryOnMount: false, refetchOnWindowFocus: false });

  if (signedIn.data) return <Navigate to='/' replace />;

  const googleStart = `${env.VITE_API_URL}/auth/google/start?redirect=${encodeURIComponent(apiReturnPath(redirect))}`;

  return (
    <main className='mx-auto flex min-h-svh w-full max-w-sm flex-col justify-center gap-6 p-6'>
      <div className='flex justify-end'>
        <LanguageSwitcher />
      </div>
      <div className='flex flex-col gap-2'>
        <h1 className='text-2xl font-semibold'>{t('appName')}</h1>
        <p className='text-muted-foreground'>{t('login.intro')}</p>
      </div>
      {error === undefined ? null : (
        <p role='alert' className='border-destructive/50 text-destructive rounded-md border p-3 text-sm'>
          {error === 'unavailable' ? t('login.googleUnavailable') : t('login.refused')}
        </p>
      )}
      <Button asChild size='lg'>
        <a href={googleStart}>{t('login.signInWithGoogle')}</a>
      </Button>
    </main>
  );
}
