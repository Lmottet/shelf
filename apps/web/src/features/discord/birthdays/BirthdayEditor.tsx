import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { createBirthday, deleteBirthday, replaceBirthday, type Birthday } from '@shelf/contract';
import { birthdayList } from '@shelf/shared';

import { NotFound } from '@/components/NotFound';
import { FormControl, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { unwrap } from '@/lib/api';

import { EntryEditor } from '../content/EntryEditor';
import { LoadFailure } from '../content/LoadFailure';
import { sentScope, sortedIds, useGuilds, type Scope } from '../content/scope';
import { ScopeField } from '../content/ScopeField';
import { textRule } from '../content/text-rule';
import { useBirthdays } from './Birthdays';
import { daysIn, monthName } from './date';

interface Values {
  name: string;
  /** As the selects hold them: empty until chosen. */
  month: string;
  day: string;
  body: string;
  /** Never "all Guilds". */
  scope: Scope;
}

const nameRule = textRule(50, { required: 'birthdays.nameRequired', tooLong: 'birthdays.nameTooLong' });
const bodyRule = textRule(2000, { required: 'birthdays.bodyRequired', tooLong: 'birthdays.bodyTooLong' });

/** The month refuses nothing by itself: a day it lacks is said under the day. */
function dayRule(day: string, { month }: { month: string }): true | 'birthdays.dayRequired' | 'birthdays.notADate' {
  const refusal = day === '' ? 'birthdays.dayRequired' : 'birthdays.notADate';
  const isInMonth = month === '' || Number(day) <= daysIn(Number(month));
  return (day !== '' && isInMonth) || refusal;
}

const MONTHS = Array.from({ length: 12 }, (_, index) => index + 1);
const DAYS = Array.from({ length: 31 }, (_, index) => index + 1);

/** The page of a new Birthday. */
export function NewBirthday() {
  return <BirthdayForm />;
}

const route = getRouteApi('/_authenticated/_frame/admin/discord/birthdays/$birthdayId');

/** The page of one Birthday, found in the list: the API has no single read. */
export function EditBirthday() {
  const { t } = useTranslation('discord');
  const { birthdayId } = route.useParams();
  const birthdays = useBirthdays();
  if (birthdays.isPending) return <p className='text-muted-foreground'>{t('loading')}</p>;
  if (birthdays.isLoadingError) return <LoadFailure error={birthdays.error} onRetry={() => void birthdays.refetch()} />;
  const birthday = birthdays.data.find((other) => other.id === birthdayId);
  return birthday ? <BirthdayForm key={birthday.id} birthday={birthday} /> : <NotFound />;
}

function BirthdayForm({ birthday }: Readonly<{ birthday?: Birthday }>) {
  const { t, i18n } = useTranslation('discord');
  const guilds = useGuilds();
  // Read once: a refetch must not undo what is being typed.
  const form = useForm<Values>({
    defaultValues: {
      name: birthday?.name ?? '',
      month: birthday ? String(birthday.month) : '',
      day: birthday ? String(birthday.day) : '',
      body: birthday?.body ?? '',
      scope: { all_guilds: false, guild_ids: sortedIds(birthday?.guild_ids ?? []) },
    },
  });
  // A field error holds the message's key, translated when shown.
  type MessageKey =
    | Exclude<ReturnType<typeof nameRule> | ReturnType<typeof bodyRule> | ReturnType<typeof dayRule>, true>
    | 'birthdays.monthRequired'
    | 'content.scopeRequired';
  const message = (error: string | undefined) => (error ? t(error as MessageKey) : undefined);

  return (
    <EntryEditor
      title={birthday ? t('birthdays.edit') : t('birthdays.create')}
      form={form}
      listKey={birthdayList.key()}
      listTo='/admin/discord/birthdays'
      save={({ name, month, day, body, scope }) => {
        const input = { name, month: Number(month), day: Number(day), body, guild_ids: sentScope(scope, guilds.data).guild_ids };
        return birthday ? unwrap(replaceBirthday(birthday.id, input)) : unwrap(createBirthday(input));
      }}
      {...(birthday
        ? {
            removal: {
              id: birthday.id,
              title: t('birthdays.deleteTitle', { name: birthday.name }),
              remove: () => unwrap(deleteBirthday(birthday.id)),
            },
          }
        : {})}
    >
      <FormField
        control={form.control}
        name='name'
        rules={{ validate: nameRule }}
        render={({ field, fieldState }) => (
          <FormItem>
            <FormLabel>{t('birthdays.name')}</FormLabel>
            <FormControl>
              <Input autoComplete='off' {...field} />
            </FormControl>
            <FormMessage>{message(fieldState.error?.message)}</FormMessage>
          </FormItem>
        )}
      />
      <div className='flex flex-wrap items-start gap-3'>
        <FormField
          control={form.control}
          name='day'
          rules={{ validate: dayRule }}
          render={({ field, fieldState }) => (
            <FormItem>
              <FormLabel>{t('birthdays.day')}</FormLabel>
              <FormControl>
                <NativeSelect {...field}>
                  <NativeSelectOption value=''>{t('birthdays.choose')}</NativeSelectOption>
                  {DAYS.map((day) => (
                    <NativeSelectOption key={day} value={day}>
                      {day}
                    </NativeSelectOption>
                  ))}
                </NativeSelect>
              </FormControl>
              <FormMessage>{message(fieldState.error?.message)}</FormMessage>
            </FormItem>
          )}
        />
        <FormField
          control={form.control}
          name='month'
          rules={{ required: 'birthdays.monthRequired', deps: 'day' }}
          render={({ field, fieldState }) => (
            <FormItem>
              <FormLabel>{t('birthdays.month')}</FormLabel>
              <FormControl>
                <NativeSelect {...field}>
                  <NativeSelectOption value=''>{t('birthdays.choose')}</NativeSelectOption>
                  {MONTHS.map((month) => (
                    <NativeSelectOption key={month} value={month}>
                      {monthName(month, i18n.resolvedLanguage)}
                    </NativeSelectOption>
                  ))}
                </NativeSelect>
              </FormControl>
              <FormMessage>{message(fieldState.error?.message)}</FormMessage>
            </FormItem>
          )}
        />
      </div>
      <FormField
        control={form.control}
        name='body'
        rules={{ validate: bodyRule }}
        render={({ field, fieldState }) => (
          <FormItem>
            <FormLabel>{t('birthdays.body')}</FormLabel>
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
        rules={{ validate: (scope) => sentScope(scope, guilds.data).guild_ids.length > 0 || 'content.scopeRequired' }}
        render={({ field, fieldState }) => (
          <ScopeField allowAll={false} value={field.value} onChange={field.onChange} error={message(fieldState.error?.message)} />
        )}
      />
    </EntryEditor>
  );
}
