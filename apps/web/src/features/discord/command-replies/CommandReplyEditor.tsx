import { useId } from 'react';

import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { CommandReply, ReplyCommand } from '@shelf/contract/model';
import { LIMITS } from '@shelf/shared';

import { Loaded } from '@/components/feedback/Loaded';
import { NotFound } from '@/components/feedback/NotFound';
import { Field } from '@/components/form/Field';
import { Fieldset } from '@/components/form/Fieldset';
import { FormField } from '@/components/ui/form';
import { Textarea } from '@/components/ui/textarea';
import { commandReplies, useCommandReplies } from '@/domain/discord-content/queries';
import { useGuilds } from '@/domain/guild/queries';

import { EntryEditor } from '../content/EntryEditor';
import { excerpt } from '../content/excerpt';
import type { MessageKey } from '../content/message-key';
import { scopeOf, sentScope, type Scope } from '../content/scope';
import { ScopeFormField } from '../content/ScopeFormField';
import { textRule } from '../content/text-rule';
import { useDescription } from './CommandReplies';

interface Values {
  command: string;
  reply: string;
  scope: Scope;
}

const replyRule = textRule(LIMITS.message, { required: 'commandReplies.replyRequired', tooLong: 'commandReplies.replyTooLong' });

const route = getRouteApi('/_authenticated/_frame/admin/discord/command-replies/$replyId');

/** The page of a new Command reply. The commands to choose from come with the list. */
export function NewCommandReply() {
  const query = useCommandReplies((held) => held);
  return <Loaded query={query}>{(list) => <ReplyForm commands={list.commands} />}</Loaded>;
}

/** The page of one Command reply, found in the list: the API has no single read. */
export function EditCommandReply() {
  const { replyId } = route.useParams();
  const query = useCommandReplies((held) => held);
  return (
    <Loaded query={query}>
      {(list) => {
        const reply = list.replies.find((other) => other.id === replyId);
        return reply ? <ReplyForm key={reply.id} commands={list.commands} reply={reply} /> : <NotFound />;
      }}
    </Loaded>
  );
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
      scope: scopeOf(reply),
    },
  });

  return (
    <EntryEditor
      title={reply ? t('commandReplies.edit') : t('commandReplies.create')}
      form={form}
      content={commandReplies}
      listTo='/admin/discord/command-replies'
      save={({ command, reply: text, scope }) => {
        const input = { command, reply: text, ...sentScope(scope, guilds.data) };
        return commandReplies.save(reply?.id, input);
      }}
      {...(reply
        ? {
            removal: {
              id: reply.id,
              title: t('commandReplies.deleteTitle', { command: reply.command, reply: excerpt(reply.reply) }),
              remove: () => commandReplies.remove(reply.id),
            },
          }
        : {})}
    >
      <FormField
        control={form.control}
        name='command'
        rules={{ required: 'commandReplies.commandRequired' satisfies MessageKey }}
        render={({ field, fieldState }) => (
          <Fieldset legend={t('commandReplies.command')} error={fieldState.error?.message}>
            {commands.map((command) => (
              <label key={command.name} className='flex items-center gap-2'>
                <input
                  type='radio'
                  name={id}
                  className='size-4 accent-primary'
                  checked={field.value === command.name}
                  onChange={() => {
                    field.onChange(command.name);
                  }}
                />
                <span>
                  /{command.name} <span className='text-sm text-muted-foreground'>{description(command)}</span>
                </span>
              </label>
            ))}
          </Fieldset>
        )}
      />
      <Field
        control={form.control}
        name='reply'
        label={t('commandReplies.reply')}
        messageValues={{ max: LIMITS.message }}
        rules={{ validate: replyRule }}
      >
        {(field) => <Textarea rows={8} {...field} />}
      </Field>
      <ScopeFormField />
    </EntryEditor>
  );
}
