import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { useOwnDiscordLink, useUnlinkDiscord } from '@/domain/discord-link/queries';

/** The Discord link with Unlink, or how to link one. It loads and fails on its own. */
export function DiscordSection() {
  const { t } = useTranslation('profile');
  const headingId = useId();
  return (
    <section aria-labelledby={headingId} className='flex flex-col items-start gap-3'>
      <h2 id={headingId} className='font-serif text-2xl font-semibold tracking-tight'>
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
    return link.error === null ? <Loading /> : <LoadFailure error={link.error} onRetry={() => void link.refetch()} />;
  }
  if (link.data === null) return <p>{t('howToLink')}</p>;

  return (
    <>
      <div className='flex w-full flex-wrap items-center justify-between gap-3'>
        <p className='min-w-0 wrap-break-word'>{t('linkedAs', { name: link.data.discord_name })}</p>
        <Button
          variant='outline'
          size='sm'
          className='max-sm:h-11'
          disabled={unlink.isPending}
          onClick={() => {
            unlink.mutate();
          }}
        >
          {t('unlink')}
        </Button>
      </div>
      {unlink.error === null ? null : <ErrorAlert>{t(errorMessageKey(unlink.error))}</ErrorAlert>}
    </>
  );
}
