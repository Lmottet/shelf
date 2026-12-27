import type { ReactNode } from 'react';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { cancelDiscordLink, confirmDiscordLink, previewDiscordLink } from '@shelf/contract';
import { ApiError, discordLinkKeys, errorMessageKey } from '@shelf/shared';

import { CenteredPage } from '@/components/CenteredPage';
import { ErrorAlert } from '@/components/ErrorAlert';
import { Button } from '@/components/ui/button';
import { unwrap } from '@/lib/api';
import { forgetLinkToken } from '@/lib/link-token';

const route = getRouteApi('/link-discord');

/** Expired, used, replaced and cancelled requests all answer this. */
function isGone(error: unknown): boolean {
  return error instanceof ApiError && error.status === 404;
}

/** Forgets the token once its request is over. */
async function spending<T>(call: Promise<T>): Promise<T> {
  try {
    const answer = await call;
    forgetLinkToken();
    return answer;
  } catch (error) {
    if (isGone(error)) forgetLinkToken();
    throw error;
  }
}

/** Where a `/link` address leads: who asks, then Confirm or Cancel. */
export function LinkDiscordPage() {
  const { token } = route.useRouteContext();
  const { t } = useTranslation('discordLink');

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

  const queryClient = useQueryClient();

  const preview = useQuery({
    queryKey: ['discord-link-request', token],
    queryFn: async ({ signal }) => {
      try {
        return await unwrap(previewDiscordLink({ token }, { signal }));
      } catch (error) {
        if (isGone(error)) forgetLinkToken();
        throw error;
      }
    },
    staleTime: Infinity,
    // Back from the profile, where the User may have unlinked.
    refetchOnMount: 'always',
  });
  const confirm = useMutation({
    mutationFn: () => spending(unwrap(confirmDiscordLink({ token }))),
    // The profile must not show what it read before.
    onSuccess: () => {
      queryClient.removeQueries({ queryKey: discordLinkKeys.own() });
    },
    // Linked meanwhile: show which side.
    onError: (error) => (isGone(error) ? undefined : preview.refetch()),
  });
  const cancel = useMutation({ mutationFn: () => spending(unwrap(cancelDiscordLink({ token }))) });

  if (confirm.isSuccess) return <Ending>{t('linked')}</Ending>;
  if (cancel.isSuccess) return <Ending>{t('cancelled')}</Ending>;
  if ([preview.error, confirm.error, cancel.error].some((error) => isGone(error))) return <Ending>{t('gone')}</Ending>;

  if (preview.data === undefined) {
    if (preview.error === null) return <p role='status'>{t('loading')}</p>;
    return (
      <>
        <ErrorAlert>{t(errorMessageKey(preview.error))}</ErrorAlert>
        <Button variant='outline' onClick={() => void preview.refetch()}>
          {t('retry')}
        </Button>
      </>
    );
  }

  const { discord_name: name, user_linked: userLinked, discord_linked: discordLinked } = preview.data;
  const isAlreadyLinked = userLinked || discordLinked;
  const failure = confirm.error ?? cancel.error;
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
      {isAlreadyLinked ? null : <p className='text-muted-foreground text-sm'>{t('question')}</p>}
    </>
  );
}
