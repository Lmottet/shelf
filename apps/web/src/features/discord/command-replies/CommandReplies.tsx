import { useQuery } from '@tanstack/react-query';
import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { listCommandReplies, type CommandReply, type CommandReplyList } from '@shelf/contract';
import { commandReplyList } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { unwrap } from '@/libs/api';

import { ContentList } from '../content/ContentList';
import { ScopeSummary } from '../content/ScopeSummary';

const route = getRouteApi('/_authenticated/_frame/admin/discord/command-replies/');

/** What `select` takes from the list: the replies, or the commands that can have them. */
export function useCommandReplies<Selected>(select: (list: CommandReplyList) => Selected) {
  return useQuery({ ...commandReplyList.options((signal) => unwrap(listCommandReplies({ signal }))), select });
}

/** What the API says a command does, in the language shown. */
export function useDescription() {
  const { i18n } = useTranslation();
  return (command: { fr: string; en: string }) => (i18n.resolvedLanguage === 'fr' ? command.fr : command.en);
}

/** Every Command reply, under its command. */
export function CommandReplies() {
  const { t } = useTranslation('discord');
  const { q = '' } = route.useSearch();
  const navigate = route.useNavigate();
  const replies = useCommandReplies((list) => list.replies);
  const { data: commands = [] } = useCommandReplies((list) => list.commands);
  const description = useDescription();

  return (
    <ContentList
      title={t('commandReplies.title')}
      empty={t('commandReplies.empty')}
      create={
        <Button asChild>
          <Link to='/admin/discord/command-replies/new'>{t('commandReplies.create')}</Link>
        </Button>
      }
      query={replies}
      texts={(reply) => [reply.reply]}
      filter={q}
      onFilter={(filter) => void navigate({ search: { q: filter || undefined }, replace: true })}
      groups={commands.map((command) => ({
        key: command.name,
        title: (
          <>
            /{command.name} <span className='text-muted-foreground text-sm font-normal'>{description(command)}</span>
          </>
        ),
        has: (reply: CommandReply) => reply.command === command.name,
      }))}
      row={(reply) => (
        <div className='flex flex-col gap-1'>
          <Link
            to='/admin/discord/command-replies/$replyId'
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
