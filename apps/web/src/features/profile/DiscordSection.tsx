import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useOwnDiscordLink, useUnlinkDiscord } from '@/domain/discord-link/queries';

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
  const link = useOwnDiscordLink();
  const unlink = useUnlinkDiscord();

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
