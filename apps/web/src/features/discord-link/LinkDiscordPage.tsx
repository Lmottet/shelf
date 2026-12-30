import type { ReactNode } from 'react';

import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { errorMessageKey, isNotFound } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { CenteredPage } from '@/components/layout/CenteredPage';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { Button } from '@/components/ui/button';
import { useLinkRequest } from '@/domain/discord-link/queries';

const route = getRouteApi('/link-discord');

/** Where a `/link` address leads: who asks, then Confirm or Cancel. */
export function LinkDiscordPage() {
  const { token } = route.useRouteContext();
  const { t } = useTranslation('discordLink');
  useDocumentTitle(t('title'));

  return (
    <CenteredPage>
      <h1 className='text-2xl font-semibold'>{t('title')}</h1>
      {/* Keyed: a second address opened in the same tab starts over. */}
      {token === undefined ? <Ending>{t('gone')}</Ending> : <LinkRequest key={token} token={token} />}
    </CenteredPage>
  );
}

/** Nothing more to do here. */
function Ending({ children }: Readonly<{ children: ReactNode }>) {
  const { t } = useTranslation('discordLink');
  return (
    <>
      <p role='status'>{children}</p>
      <Button asChild variant='outline'>
        <Link to='/'>{t('home')}</Link>
      </Button>
    </>
  );
}

function LinkRequest({ token }: Readonly<{ token: string }>) {
  const { t } = useTranslation(['discordLink', 'errors']);

  const { preview, confirm, cancel } = useLinkRequest(token);

  if (confirm.isSuccess) return <Ending>{t('linked')}</Ending>;
  if (cancel.isSuccess) return <Ending>{t('cancelled')}</Ending>;
  if ([preview.error, confirm.error, cancel.error].some((error) => isNotFound(error))) return <Ending>{t('gone')}</Ending>;

  if (preview.data === undefined) {
    return preview.error === null ? <Loading /> : <LoadFailure error={preview.error} onRetry={() => void preview.refetch()} />;
  }

  const { discord_name: name, user_linked: userLinked, discord_linked: discordLinked } = preview.data;
  const isAlreadyLinked = userLinked || discordLinked;
  const failure = latestPress(confirm, cancel).error;
  const isPending = confirm.isPending || cancel.isPending;

  return (
    <>
      <p className='wrap-break-word'>{t('asks', { name })}</p>
      {isAlreadyLinked ? null : <p>{t('onlyYours')}</p>}
      {userLinked ? <ErrorAlert>{t('userLinked')}</ErrorAlert> : null}
      {discordLinked ? <ErrorAlert>{t('discordLinked')}</ErrorAlert> : null}
      {failure === null || isAlreadyLinked ? null : <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert>}
      <div className='flex flex-col gap-2'>
        {isAlreadyLinked ? (
          <Button asChild size='lg'>
            <Link to='/profile'>{t('profile')}</Link>
          </Button>
        ) : null}
        {isAlreadyLinked ? null : (
          <Button
            size='lg'
            disabled={isPending}
            onClick={() => {
              confirm.mutate();
            }}
          >
            {t('confirm')}
          </Button>
        )}
        <Button
          size='lg'
          variant='outline'
          disabled={isPending}
          onClick={() => {
            cancel.mutate();
          }}
        >
          {t('cancel')}
        </Button>
      </div>
      {isAlreadyLinked ? null : <p className='text-sm text-muted-foreground'>{t('question')}</p>}
    </>
  );
}
