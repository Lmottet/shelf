import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { createRandomReply, deleteRandomReply, replaceRandomReply, type RandomReply } from '@shelf/contract';
import { randomReplyList } from '@shelf/shared';

import { NotFound } from '@/components/feedback/NotFound';
import { FormControl, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';
import { Textarea } from '@/components/ui/textarea';
import { unwrap } from '@/libs/api';

import { EntryEditor } from '../content/EntryEditor';
import { excerpt } from '../content/excerpt';
import { Loaded } from '../content/Loaded';
import { scopeOf, sentScope, useGuilds, type Scope } from '../content/scope';
import { ScopeFormField } from '../content/ScopeFormField';
import { MESSAGE_CHARS, textRule } from '../content/text-rule';
import { useRandomReplies } from './RandomReplies';

interface Values {
  reply: string;
  scope: Scope;
}

const replyRule = textRule(MESSAGE_CHARS, { required: 'randomReplies.replyRequired', tooLong: 'randomReplies.replyTooLong' });

/** The page of a new Random reply. */
export function NewRandomReply() {
  return <ReplyForm />;
}

const route = getRouteApi('/_authenticated/_frame/admin/discord/random-replies/$replyId');

/** The page of one Random reply, found in the list: the API has no single read. */
export function EditRandomReply() {
  const { replyId } = route.useParams();
  return (
    <Loaded query={useRandomReplies()}>
      {(replies) => {
        const held = replies.find((other) => other.id === replyId);
        return held ? <ReplyForm key={held.id} reply={held} /> : <NotFound />;
      }}
    </Loaded>
  );
}

function ReplyForm({ reply: held }: Readonly<{ reply?: RandomReply }>) {
  const { t } = useTranslation('discord');
  const guilds = useGuilds();
  // Read once: a refetch must not undo what is being typed.
  const form = useForm<Values>({
    defaultValues: {
      reply: held?.reply ?? '',
      scope: scopeOf(held),
    },
  });
  // A field error holds the message's key, translated when shown.
  type MessageKey = Exclude<ReturnType<typeof replyRule>, true>;
  const message = (error: string | undefined) => (error ? t(error as MessageKey) : undefined);

  return (
    <EntryEditor
      title={held ? t('randomReplies.edit') : t('randomReplies.create')}
      form={form}
      listKey={randomReplyList.key()}
      listTo='/admin/discord/random-replies'
      save={({ reply, scope }) => {
        const input = { reply, ...sentScope(scope, guilds.data) };
        return held ? unwrap(replaceRandomReply(held.id, input)) : unwrap(createRandomReply(input));
      }}
      {...(held
        ? {
            removal: {
              id: held.id,
              title: t('randomReplies.deleteTitle', { reply: excerpt(held.reply) }),
              remove: () => unwrap(deleteRandomReply(held.id)),
            },
          }
        : {})}
    >
      <FormField
        control={form.control}
        name='reply'
        rules={{ validate: replyRule }}
        render={({ field, fieldState }) => (
          <FormItem>
            <FormLabel>{t('randomReplies.reply')}</FormLabel>
            <FormControl>
              <Textarea rows={6} {...field} />
            </FormControl>
            <FormMessage>{message(fieldState.error?.message)}</FormMessage>
          </FormItem>
        )}
      />
      <ScopeFormField />
    </EntryEditor>
  );
}
