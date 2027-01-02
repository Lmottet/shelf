import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Trigger } from '@shelf/contract/model';
import { isWithin, LIMITS } from '@shelf/shared';

import { Loaded } from '@/components/feedback/Loaded';
import { NotFound } from '@/components/feedback/NotFound';
import { Field } from '@/components/form/Field';
import { Textarea } from '@/components/ui/textarea';
import { triggers, useTriggers } from '@/domain/discord-content/queries';
import { useGuilds } from '@/domain/guild/queries';

import { EntryEditor } from '../content/EntryEditor';
import type { MessageKey } from '../content/message-key';
import { scopeOf, sentScope, type Scope } from '../content/scope';
import { ScopeFormField } from '../content/ScopeFormField';
import { textRule } from '../content/text-rule';

interface Values {
  /** One keyword a line. */
  keywords: string;
  reply: string;
  scope: Scope;
}

/** The keywords as they are sent: one a line, trimmed, blank lines and repeats left out. */
function typedKeywords(text: string): string[] {
  const lines = text.split('\n').map((line) => line.trim());
  return [...new Set(lines.filter((line) => line !== ''))];
}

/** What is wrong with the keywords, as the API applies it, in code points. */
function keywordsRefusal(keywords: string[]): MessageKey | undefined {
  if (keywords.length === 0) return 'triggers.keywordsRequired';
  if (keywords.length > LIMITS.keywords) return 'triggers.keywordsTooMany';
  const isOutOfBounds = keywords.some((keyword) => isWithin(keyword, LIMITS.keywordMin - 1) || !isWithin(keyword, LIMITS.keywordMax));
  return isOutOfBounds ? 'triggers.keywordLength' : undefined;
}

/** Answers true, or the key of what is wrong. */
const keywordsRule = (text: string) => keywordsRefusal(typedKeywords(text)) ?? true;

const replyRule = textRule(LIMITS.message, { required: 'triggers.replyRequired', tooLong: 'triggers.replyTooLong' });

/** The page of a new Trigger. */
export function NewTrigger() {
  return <TriggerForm />;
}

const route = getRouteApi('/_authenticated/_frame/admin/discord/triggers/$triggerId');

/** The page of one Trigger, found in the list: the API has no single read. */
export function EditTrigger() {
  const { triggerId } = route.useParams();
  return (
    <Loaded query={useTriggers()}>
      {(triggers) => {
        const trigger = triggers.find((other) => other.id === triggerId);
        return trigger ? <TriggerForm key={trigger.id} trigger={trigger} /> : <NotFound />;
      }}
    </Loaded>
  );
}

function TriggerForm({ trigger }: Readonly<{ trigger?: Trigger }>) {
  const { t } = useTranslation('discord');
  const guilds = useGuilds();
  // Read once: a refetch must not undo what is being typed.
  const form = useForm<Values>({
    defaultValues: {
      keywords: trigger?.keywords.join('\n') ?? '',
      reply: trigger?.reply ?? '',
      scope: scopeOf(trigger),
    },
  });

  return (
    <EntryEditor
      title={trigger ? t('triggers.edit') : t('triggers.create')}
      form={form}
      content={triggers}
      listTo='/admin/discord/triggers'
      save={({ keywords, reply, scope }) => {
        const input = { keywords: typedKeywords(keywords), reply, ...sentScope(scope, guilds.data) };
        return triggers.save(trigger?.id, input);
      }}
      {...(trigger
        ? {
            removal: {
              id: trigger.id,
              title: t('triggers.deleteTitle', { keyword: trigger.keywords[0] ?? '' }),
              remove: () => triggers.remove(trigger.id),
            },
          }
        : {})}
    >
      <Field
        control={form.control}
        name='keywords'
        label={t('triggers.keywords')}
        rules={{ validate: keywordsRule }}
        description={t('triggers.keywordsHint')}
      >
        {(field) => <Textarea rows={4} {...field} />}
      </Field>
      <Field control={form.control} name='reply' label={t('triggers.reply')} messageValues={{ max: LIMITS.message }} rules={{ validate: replyRule }}>
        {(field) => <Textarea rows={6} {...field} />}
      </Field>
      <ScopeFormField />
    </EntryEditor>
  );
}
