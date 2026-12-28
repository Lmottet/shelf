import { useQuery } from '@tanstack/react-query';
import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { listRandomReplies } from '@shelf/contract';
import { randomReplyList } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { unwrap } from '@/libs/api';

import { ContentList } from '../content/ContentList';
import { ScopeSummary } from '../content/ScopeSummary';

const route = getRouteApi('/_authenticated/_frame/admin/discord/random-replies/');

export function useRandomReplies() {
  return useQuery(randomReplyList.options((signal) => unwrap(listRandomReplies({ signal }))));
}

/** Every Random reply, by text. */
export function RandomReplies() {
  const { t } = useTranslation('discord');
  const { q = '' } = route.useSearch();
  const navigate = route.useNavigate();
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
      filter={q}
      onFilter={(filter) => void navigate({ search: { q: filter || undefined }, replace: true })}
      row={(reply) => (
        <div className='flex flex-col gap-1'>
          <Link
            to='/admin/discord/random-replies/$replyId'
            params={{ replyId: reply.id }}
            className='line-clamp-2 font-medium wrap-break-word whitespace-pre-line underline'
          >
            {reply.reply}
          </Link>
          <ScopeSummary scope={reply} />
        </div>
      )}
    />
  );
}
