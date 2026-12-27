import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { createRandomReply, deleteRandomReply, replaceRandomReply, type RandomReply } from '@shelf/contract';
import { randomReplyList } from '@shelf/shared';

import { NotFound } from '@/components/NotFound';
import { FormControl, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';
import { Textarea } from '@/components/ui/textarea';
import { unwrap } from '@/lib/api';

import { EntryEditor } from '../content/EntryEditor';
import { LoadFailure } from '../content/LoadFailure';
import { sentScope, sortedIds, useGuilds, type Scope } from '../content/scope';
import { ScopeField } from '../content/ScopeField';
import { textRule } from '../content/text-rule';
import { useRandomReplies } from './RandomReplies';

interface Values {
  reply: string;
  scope: Scope;
}

const replyRule = textRule(2000, { required: 'randomReplies.replyRequired', tooLong: 'randomReplies.replyTooLong' });

/** The page of a new Random reply. */
export function NewRandomReply() {
  return <ReplyForm />;
}

const route = getRouteApi('/_authenticated/_frame/admin/discord/random-replies/$replyId');

/** The page of one Random reply, found in the list: the API has no single read. */
export function EditRandomReply() {
  const { t } = useTranslation('discord');
  const { replyId } = route.useParams();
  const replies = useRandomReplies();
  if (replies.isPending) return <p className='text-muted-foreground'>{t('loading')}</p>;
  if (replies.isLoadingError) return <LoadFailure error={replies.error} onRetry={() => void replies.refetch()} />;
  const held = replies.data.find((other) => other.id === replyId);
  return held ? <ReplyForm key={held.id} reply={held} /> : <NotFound />;
}

function ReplyForm({ reply: held }: Readonly<{ reply?: RandomReply }>) {
  const { t } = useTranslation('discord');
  const guilds = useGuilds();
  // Read once: a refetch must not undo what is being typed.
  const form = useForm<Values>({
    defaultValues: {
      reply: held?.reply ?? '',
      scope: { all_guilds: held?.all_guilds ?? true, guild_ids: sortedIds(held?.guild_ids ?? []) },
    },
  });
  // A field error holds the message's key, translated when shown.
  type MessageKey = Exclude<ReturnType<typeof replyRule>, true> | 'content.scopeRequired';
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
              title: t('randomReplies.deleteTitle'),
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
