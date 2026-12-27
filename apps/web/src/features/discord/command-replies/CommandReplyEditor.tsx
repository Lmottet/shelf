import { useId } from 'react';

import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import {
  createCommandReply,
  deleteCommandReply,
  replaceCommandReply,
  type CommandReply,
  type CommandReplyList,
  type ReplyCommand,
} from '@shelf/contract';
import { commandReplyList } from '@shelf/shared';

import { NotFound } from '@/components/NotFound';
import { FormControl, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';
import { Textarea } from '@/components/ui/textarea';
import { unwrap } from '@/lib/api';

import { EntryEditor } from '../content/EntryEditor';
import { LoadFailure } from '../content/LoadFailure';
import { sentScope, sortedIds, useGuilds, type Scope } from '../content/scope';
import { ScopeField } from '../content/ScopeField';
import { textRule } from '../content/text-rule';
import { useCommandReplies, useDescription } from './CommandReplies';

interface Values {
  command: string;
  reply: string;
  scope: Scope;
}

const replyRule = textRule(2000, { required: 'commandReplies.replyRequired', tooLong: 'commandReplies.replyTooLong' });

const route = getRouteApi('/_authenticated/_frame/admin/discord/command-replies/$replyId');

/** The page of a new Command reply. The commands to choose from come with the list. */
export function NewCommandReply() {
  return <Loaded>{(list) => <ReplyForm commands={list.commands} />}</Loaded>;
}

/** The page of one Command reply, found in the list: the API has no single read. */
export function EditCommandReply() {
  const { replyId } = route.useParams();
  return (
    <Loaded>
      {(list) => {
        const reply = list.replies.find((other) => other.id === replyId);
        return reply ? <ReplyForm key={reply.id} commands={list.commands} reply={reply} /> : <NotFound />;
      }}
    </Loaded>
  );
}

function Loaded({ children }: Readonly<{ children: (list: CommandReplyList) => React.ReactNode }>) {
  const { t } = useTranslation('discord');
  const list = useCommandReplies((held) => held);
  if (list.isPending) return <p className='text-muted-foreground'>{t('loading')}</p>;
  if (list.isLoadingError) return <LoadFailure error={list.error} onRetry={() => void list.refetch()} />;
  return <>{children(list.data)}</>;
}

function ReplyForm({ commands, reply }: Readonly<{ commands: ReplyCommand[]; reply?: CommandReply }>) {
  const { t } = useTranslation('discord');
  const id = useId();
  const guilds = useGuilds();
  const description = useDescription();
  // Read once: a refetch must not undo what is being typed.
  const form = useForm<Values>({
    defaultValues: {
      command: reply?.command ?? '',
      reply: reply?.reply ?? '',
      scope: { all_guilds: reply?.all_guilds ?? true, guild_ids: sortedIds(reply?.guild_ids ?? []) },
    },
  });
  // A field error holds the message's key, translated when shown.
  type MessageKey = Exclude<ReturnType<typeof replyRule>, true> | 'commandReplies.commandRequired' | 'content.scopeRequired';
  const message = (error: string | undefined) => (error ? t(error as MessageKey) : undefined);

  return (
    <EntryEditor
      title={reply ? t('commandReplies.edit') : t('commandReplies.create')}
      form={form}
      listKey={commandReplyList.key()}
      changeHeld={(held, change) => {
        const kept = held as CommandReplyList;
        return { ...kept, replies: change(kept.replies) };
      }}
      listTo='/admin/discord/command-replies'
      save={({ command, reply: text, scope }) => {
        const input = { command, reply: text, ...sentScope(scope, guilds.data) };
        return reply ? unwrap(replaceCommandReply(reply.id, input)) : unwrap(createCommandReply(input));
      }}
      {...(reply
        ? {
            removal: {
              id: reply.id,
              title: t('commandReplies.deleteTitle', { command: reply.command }),
              remove: () => unwrap(deleteCommandReply(reply.id)),
            },
          }
        : {})}
    >
      <FormField
        control={form.control}
        name='command'
        rules={{ required: 'commandReplies.commandRequired' }}
        render={({ field, fieldState }) => (
          <fieldset className='flex flex-col gap-2' aria-describedby={fieldState.error ? `${id}-error` : undefined}>
            <legend className='mb-2 text-sm font-medium'>{t('commandReplies.command')}</legend>
            {commands.map((command) => (
              <label key={command.name} className='flex items-center gap-2'>
                <input
                  type='radio'
                  name={id}
                  className='accent-primary size-4'
                  checked={field.value === command.name}
                  onChange={() => {
                    field.onChange(command.name);
                  }}
                />
                <span>
                  /{command.name} <span className='text-muted-foreground text-sm'>{description(command)}</span>
                </span>
              </label>
            ))}
            {fieldState.error ? (
              <p id={`${id}-error`} className='text-destructive text-sm'>
                {message(fieldState.error.message)}
              </p>
            ) : null}
          </fieldset>
        )}
      />
      <FormField
        control={form.control}
        name='reply'
        rules={{ validate: replyRule }}
        render={({ field, fieldState }) => (
          <FormItem>
            <FormLabel>{t('commandReplies.reply')}</FormLabel>
            <FormControl>
              <Textarea rows={8} {...field} />
            </FormControl>
            <FormMessage>{message(fieldState.error?.message)}</FormMessage>
          </FormItem>
        )}
      />
      <FormField
        control={form.control}
        name='scope'
        rules={{
          validate: (scope) => {
            const sent = sentScope(scope, guilds.data);
            return sent.all_guilds || sent.guild_ids.length > 0 || 'content.scopeRequired';
          },
        }}
        render={({ field, fieldState }) => <ScopeField value={field.value} onChange={field.onChange} error={message(fieldState.error?.message)} />}
      />
    </EntryEditor>
  );
}
