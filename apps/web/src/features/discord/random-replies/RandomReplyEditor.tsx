import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { RandomReply } from '@shelf/contract/model';
import { LIMITS } from '@shelf/shared';

import { Loaded } from '@/components/feedback/Loaded';
import { NotFound } from '@/components/feedback/NotFound';
import { Field } from '@/components/form/Field';
import { Textarea } from '@/components/ui/textarea';
import { randomReplies, useRandomReplies } from '@/domain/discord-content/queries';
import { useGuilds } from '@/domain/guild/queries';

import { EntryEditor } from '../content/EntryEditor';
import { excerpt } from '../content/excerpt';
import { scopeOf, sentScope, type Scope } from '../content/scope';
import { ScopeFormField } from '../content/ScopeFormField';
import { textRule } from '../content/text-rule';

interface Values {
  reply: string;
  scope: Scope;
}

const replyRule = textRule(LIMITS.message, { required: 'randomReplies.replyRequired', tooLong: 'randomReplies.replyTooLong' });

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

  return (
    <EntryEditor
      title={held ? t('randomReplies.edit') : t('randomReplies.create')}
      form={form}
      content={randomReplies}
      listTo='/admin/discord/random-replies'
      save={({ reply, scope }) => {
        const input = { reply, ...sentScope(scope, guilds.data) };
        return randomReplies.save(held?.id, input);
      }}
      {...(held
        ? {
            removal: {
              id: held.id,
              title: t('randomReplies.deleteTitle', { reply: excerpt(held.reply) }),
              remove: () => randomReplies.remove(held.id),
            },
          }
        : {})}
    >
      <Field
        control={form.control}
        name='reply'
        label={t('randomReplies.reply')}
        messageValues={{ max: LIMITS.message }}
        rules={{ validate: replyRule }}
      >
        {(field) => <Textarea rows={6} {...field} />}
      </Field>
      <ScopeFormField />
    </EntryEditor>
  );
}
