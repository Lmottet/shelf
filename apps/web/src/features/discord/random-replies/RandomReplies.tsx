import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';
import { useRandomReplies } from '@/domain/discord-content/queries';

import { ContentList } from '../content/ContentList';
import { ScopeSummary } from '../content/ScopeSummary';

/** Every Random reply, by text. */
export function RandomReplies() {
  const { t } = useTranslation('discord');
  const replies = useRandomReplies();

  return (
    <ContentList
      title={t('randomReplies.title')}
      empty={t('randomReplies.empty')}
      create={
        <Button asChild>
          <Link to='/admin/discord/random-replies/new'>{t('randomReplies.create')}</Link>
        </Button>
      }
      query={replies}
      texts={(reply) => [reply.reply]}
      row={(reply) => (
        <div className='flex flex-col gap-1'>
          <Link to='/admin/discord/random-replies/$replyId' params={{ replyId: reply.id }} className='font-medium underline pointer-coarse:min-h-11'>
            <span className='line-clamp-2 wrap-break-word whitespace-pre-line'>{reply.reply}</span>
          </Link>
          <ScopeSummary scope={reply} />
        </div>
      )}
    />
  );
}
