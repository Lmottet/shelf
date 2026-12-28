import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { createTrigger, deleteTrigger, replaceTrigger, type Trigger } from '@shelf/contract';
import { triggerList } from '@shelf/shared';

import { NotFound } from '@/components/feedback/NotFound';
import { FormControl, FormDescription, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';
import { Textarea } from '@/components/ui/textarea';
import { unwrap } from '@/libs/api';

import { EntryEditor } from '../content/EntryEditor';
import { Loaded } from '../content/Loaded';
import { scopeOf, sentScope, useGuilds, type Scope } from '../content/scope';
import { ScopeFormField } from '../content/ScopeFormField';
import { MESSAGE_CHARS, textRule } from '../content/text-rule';
import { useTriggers } from './Triggers';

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
function keywordsRefusal(keywords: string[]) {
  if (keywords.length === 0) return 'triggers.keywordsRequired';
  if (keywords.length > 20) return 'triggers.keywordsTooMany';
  const isOutOfBounds = keywords.some((keyword) => {
    const length = Array.from(keyword).length;
    return length < 2 || length > 100;
  });
  return isOutOfBounds ? 'triggers.keywordLength' : undefined;
}

/** Answers true, or the key of what is wrong. */
const keywordsRule = (text: string) => keywordsRefusal(typedKeywords(text)) ?? true;

const replyRule = textRule(MESSAGE_CHARS, { required: 'triggers.replyRequired', tooLong: 'triggers.replyTooLong' });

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
  // A field error holds the message's key, translated when shown.
  type MessageKey = Exclude<ReturnType<typeof keywordsRule> | ReturnType<typeof replyRule>, true>;
  const message = (error: string | undefined) => (error ? t(error as MessageKey) : undefined);

  return (
    <EntryEditor
      title={trigger ? t('triggers.edit') : t('triggers.create')}
      form={form}
      listKey={triggerList.key()}
      listTo='/admin/discord/triggers'
      save={({ keywords, reply, scope }) => {
        const input = { keywords: typedKeywords(keywords), reply, ...sentScope(scope, guilds.data) };
        return trigger ? unwrap(replaceTrigger(trigger.id, input)) : unwrap(createTrigger(input));
      }}
      {...(trigger
        ? {
            removal: {
              id: trigger.id,
              title: t('triggers.deleteTitle', { keyword: trigger.keywords[0] ?? '' }),
              remove: () => unwrap(deleteTrigger(trigger.id)),
            },
          }
        : {})}
    >
      <FormField
        control={form.control}
        name='keywords'
        rules={{ validate: keywordsRule }}
        render={({ field, fieldState }) => (
          <FormItem>
            <FormLabel>{t('triggers.keywords')}</FormLabel>
            <FormControl>
              <Textarea rows={4} {...field} />
            </FormControl>
            <FormDescription>{t('triggers.keywordsHint')}</FormDescription>
            <FormMessage>{message(fieldState.error?.message)}</FormMessage>
          </FormItem>
        )}
      />
      <FormField
        control={form.control}
        name='reply'
        rules={{ validate: replyRule }}
        render={({ field, fieldState }) => (
          <FormItem>
            <FormLabel>{t('triggers.reply')}</FormLabel>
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
