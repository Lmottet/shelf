import { useId } from 'react';

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { deleteOwnDiscordLink, getOwnDiscordLink } from '@shelf/contract';
import { discordLinkKeys, errorMessageKey, isNotFound, ownDiscordLinkQueryOptions } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { unwrap } from '@/libs/api';

const ownLink = ownDiscordLinkQueryOptions(async (signal) => {
  try {
    return await unwrap(getOwnDiscordLink({ signal }));
  } catch (error) {
    // No link: the API answers 404.
    if (isNotFound(error)) return null;
    throw error;
  }
});

/** The Discord link with Unlink, or how to link one. It loads and fails on its own. */
export function DiscordSection() {
  const { t } = useTranslation('profile');
  const headingId = useId();
  return (
    <section aria-labelledby={headingId} className='flex flex-col items-start gap-3'>
      <h2 id={headingId} className='text-lg font-semibold'>
        {t('discord')}
      </h2>
      <OwnLink />
    </section>
  );
}

function OwnLink() {
  const { t } = useTranslation(['profile', 'errors']);
  const queryClient = useQueryClient();

  const link = useQuery(ownLink);
  const unlink = useMutation({
    mutationFn: async () => {
      try {
        await unwrap(deleteOwnDiscordLink());
      } catch (error) {
        // Already gone: /unlink on Discord, or another tab.
        if (!isNotFound(error)) throw error;
      }
    },
    onSuccess: async () => {
      // A refetch begun before could answer later, with the old link.
      await queryClient.cancelQueries({ queryKey: discordLinkKeys.own() });
      queryClient.setQueryData(discordLinkKeys.own(), null);
    },
  });

  if (link.data === undefined) {
    if (link.error === null) return <p role='status'>{t('loading')}</p>;
    return (
      <>
        <ErrorAlert>{t(errorMessageKey(link.error))}</ErrorAlert>
        <Button variant='outline' onClick={() => void link.refetch()}>
          {t('retry')}
        </Button>
      </>
    );
  }
  if (link.data === null) return <p>{t('howToLink')}</p>;

  return (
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
  );
}
