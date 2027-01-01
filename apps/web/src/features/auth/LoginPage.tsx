import { useQuery } from '@tanstack/react-query';
import { getRouteApi, Link, Navigate } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { LargeProxy } from '@/capabilities/proxy-mascot/LargeProxy';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { CenteredPage } from '@/components/layout/CenteredPage';
import { Button } from '@/components/ui/button';
import { rememberMember } from '@/libs/cookies/member-marker';
import { env } from '@/libs/env';
import { meQuery } from '@/libs/session/session';
import { apiReturnPath } from '@/utils/return-path';

const route = getRouteApi('/login');

const refusals = { '1': 'refused', unavailable: 'googleUnavailable', disabled: 'disabled' } as const;

/** The sign-in page: one button, to Google, and why the last attempt failed, if it did. */
export function LoginPage() {
  const { t } = useTranslation(['login', 'app']);
  const { redirect, error } = route.useSearch();
  // Shown at once; a User who is already signed in moves on as soon as the API answers.
  // Never asked again once known: a late answer could undo a language switched meanwhile.
  const signedIn = useQuery({ ...meQuery, staleTime: Infinity, retry: false, retryOnMount: false, refetchOnWindowFocus: false });

  if (signedIn.data) return <Navigate to='/' replace />;

  const googleStart = `${env.VITE_API_URL}/auth/google/start?redirect=${encodeURIComponent(apiReturnPath(redirect))}`;

  return (
    <CenteredPage>
      <LargeProxy isCrowded={error !== undefined} />
      <div className='flex flex-col gap-2'>
        <h1 className='text-4xl leading-[1.15] font-semibold tracking-tight'>{t('app:appName')}</h1>
        <p className='text-muted-foreground'>{t('intro')}</p>
      </div>
      {error === undefined ? null : <ErrorAlert>{t(refusals[error])}</ErrorAlert>}
      <Button asChild size='lg'>
        <a
          href={googleStart}
          onClick={rememberMember}
          // A middle-click opens Google in a new tab without a `click`.
          onAuxClick={(event) => {
            if (event.button === 1) rememberMember();
          }}
        >
          {t('signIn')}
        </a>
      </Button>
      <Link to='/privacy' className='self-center touch-link text-sm text-muted-foreground underline underline-offset-4'>
        {t('privacy')}
      </Link>
    </CenteredPage>
  );
}
