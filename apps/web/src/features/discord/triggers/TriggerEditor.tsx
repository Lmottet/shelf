import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { createTrigger, deleteTrigger, replaceTrigger, type Trigger } from '@shelf/contract';
import { triggerList } from '@shelf/shared';

import { NotFound } from '@/components/NotFound';
import { FormControl, FormDescription, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';
import { Textarea } from '@/components/ui/textarea';
import { unwrap } from '@/lib/api';

import { EntryEditor } from '../content/EntryEditor';
import { LoadFailure } from '../content/LoadFailure';
import { sentScope, sortedIds, useGuilds, type Scope } from '../content/scope';
import { ScopeField } from '../content/ScopeField';
import { textRule } from '../content/text-rule';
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

const replyRule = textRule(2000, { required: 'triggers.replyRequired', tooLong: 'triggers.replyTooLong' });

/** The page of a new Trigger. */
export function NewTrigger() {
  return <TriggerForm />;
}

const route = getRouteApi('/_authenticated/_frame/admin/discord/triggers/$triggerId');

/** The page of one Trigger, found in the list: the API has no single read. */
export function EditTrigger() {
  const { t } = useTranslation('discord');
  const { triggerId } = route.useParams();
  const triggers = useTriggers();
  if (triggers.isPending) return <p className='text-muted-foreground'>{t('loading')}</p>;
  if (triggers.isLoadingError) return <LoadFailure error={triggers.error} onRetry={() => void triggers.refetch()} />;
  const trigger = triggers.data.find((other) => other.id === triggerId);
  return trigger ? <TriggerForm key={trigger.id} trigger={trigger} /> : <NotFound />;
}

function TriggerForm({ trigger }: Readonly<{ trigger?: Trigger }>) {
  const { t } = useTranslation('discord');
  const guilds = useGuilds();
  // Read once: a refetch must not undo what is being typed.
  const form = useForm<Values>({
    defaultValues: {
      keywords: trigger?.keywords.join('\n') ?? '',
      reply: trigger?.reply ?? '',
      scope: { all_guilds: trigger?.all_guilds ?? true, guild_ids: sortedIds(trigger?.guild_ids ?? []) },
    },
  });
  // A field error holds the message's key, translated when shown.
  type MessageKey = Exclude<ReturnType<typeof keywordsRule> | ReturnType<typeof replyRule>, true> | 'content.scopeRequired';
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
