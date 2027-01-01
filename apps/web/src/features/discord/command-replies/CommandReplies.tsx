import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { CommandReply } from '@shelf/contract/model';

import { Button } from '@/components/ui/button';
import { useCommandReplies } from '@/domain/discord-content/queries';
import { useLanguage } from '@/libs/i18n';

import { ContentList } from '../content/ContentList';
import { ScopeSummary } from '../content/ScopeSummary';

/** What the API says a command does, in the language shown. */
export function useDescription() {
  const language = useLanguage();
  return (command: { fr: string; en: string }) => command[language];
}

/** Every Command reply, under its command. */
export function CommandReplies() {
  const { t } = useTranslation('discord');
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
      groups={commands.map((command) => ({
        key: command.name,
        title: (
          <>
            /{command.name} <span className='text-sm font-normal text-muted-foreground'>{description(command)}</span>
          </>
        ),
        has: (reply: CommandReply) => reply.command === command.name,
      }))}
      row={(reply) => (
        <div className='flex flex-col gap-1'>
          <Link to='/admin/discord/command-replies/$replyId' params={{ replyId: reply.id }} className='font-medium underline pointer-coarse:min-h-11'>
            <span className='line-clamp-2 wrap-break-word whitespace-pre-line'>{reply.reply}</span>
          </Link>
          <ScopeSummary scope={reply} />
        </div>
      )}
    />
  );
}
