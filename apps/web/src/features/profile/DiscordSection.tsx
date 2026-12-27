import { useId } from 'react';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { deleteOwnDiscordLink, getOwnDiscordLink } from '@shelf/contract';
import { ApiError, discordLinkKeys, errorMessageKey, ownDiscordLinkQueryOptions } from '@shelf/shared';

import { ErrorAlert } from '@/components/ErrorAlert';
import { Button } from '@/components/ui/button';
import { unwrap } from '@/lib/api';

/** There is no link: the API answers 404. */
function isNone(error: unknown): boolean {
  return error instanceof ApiError && error.status === 404;
}

const ownLink = ownDiscordLinkQueryOptions(async (signal) => {
  try {
    return await unwrap(getOwnDiscordLink({ signal }));
  } catch (error) {
    if (isNone(error)) return null;
    throw error;
  }
});

/** The linked Discord account with Unlink, or how to link one. It loads and fails on its own. */
export function DiscordSection() {
  const { t } = useTranslation(['profile', 'errors']);
  const queryClient = useQueryClient();
  const heading = useId();

  const link = useQuery(ownLink);
  const unlink = useMutation({
    mutationFn: async () => {
      try {
        await unwrap(deleteOwnDiscordLink());
      } catch (error) {
        // Already gone: /unlink on Discord, or another tab.
        if (!isNone(error)) throw error;
      }
    },
    onSuccess: async () => {
      // A refetch begun before could answer later, with the old link.
      await queryClient.cancelQueries({ queryKey: discordLinkKeys.own() });
      queryClient.setQueryData(discordLinkKeys.own(), null);
    },
  });

  return (
    <section aria-labelledby={heading} className='flex flex-col items-start gap-3'>
      <h2 id={heading} className='text-lg font-semibold'>
        {t('discord')}
      </h2>
      {link.data === undefined ? (
        link.error === null ? (
          <p role='status'>{t('loading')}</p>
        ) : (
          <>
            <ErrorAlert>{t(errorMessageKey(link.error))}</ErrorAlert>
            <Button variant='outline' onClick={() => void link.refetch()}>
              {t('retry')}
            </Button>
          </>
        )
      ) : link.data === null ? (
        <p>{t('howToLink')}</p>
      ) : (
        <>
          <p className='wrap-break-word'>{t('linkedAs', { name: link.data.discord_name })}</p>
          <Button
            variant='outline'
            disabled={unlink.isPending}
            onClick={() => {
              unlink.mutate();
            }}
          >
            {t('unlink')}
          </Button>
          {unlink.error === null ? null : <ErrorAlert>{t(errorMessageKey(unlink.error))}</ErrorAlert>}
        </>
      )}
    </section>
  );
}
