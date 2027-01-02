import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Birthday } from '@shelf/contract/model';
import { LIMITS } from '@shelf/shared';

import { Loaded } from '@/components/feedback/Loaded';
import { NotFound } from '@/components/feedback/NotFound';
import { Field } from '@/components/form/Field';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { birthdays, useBirthdays } from '@/domain/discord-content/queries';
import { useGuilds } from '@/domain/guild/queries';
import { useLanguage } from '@/libs/i18n';
import { formatMonth } from '@/utils/format';

import { EntryEditor } from '../content/EntryEditor';
import type { MessageKey } from '../content/message-key';
import { sentScope, sortedIds, type Scope } from '../content/scope';
import { ScopeFormField } from '../content/ScopeFormField';
import { textRule } from '../content/text-rule';
import { daysIn } from './date';

interface Values {
  name: string;
  /** As the selects hold them: empty until chosen. */
  month: string;
  day: string;
  body: string;
  /** Never "all Guilds". */
  scope: Scope;
}

const nameRule = textRule(LIMITS.discordName, { required: 'birthdays.nameRequired', tooLong: 'birthdays.nameTooLong' });
const bodyRule = textRule(LIMITS.message, { required: 'birthdays.bodyRequired', tooLong: 'birthdays.bodyTooLong' });

/** The month refuses nothing by itself: a day it lacks is said under the day. */
function dayRule(day: string, { month }: { month: string }): true | MessageKey {
  const refusal: MessageKey = day === '' ? 'birthdays.dayRequired' : 'birthdays.notADate';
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
  const { birthdayId } = route.useParams();
  return (
    <Loaded query={useBirthdays()}>
      {(birthdays) => {
        const birthday = birthdays.find((other) => other.id === birthdayId);
        return birthday ? <BirthdayForm key={birthday.id} birthday={birthday} /> : <NotFound />;
      }}
    </Loaded>
  );
}

function BirthdayForm({ birthday }: Readonly<{ birthday?: Birthday }>) {
  const language = useLanguage();
  const { t } = useTranslation('discord');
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

  return (
    <EntryEditor
      title={birthday ? t('birthdays.edit') : t('birthdays.create')}
      form={form}
      content={birthdays}
      listTo='/admin/discord/birthdays'
      save={({ name, month, day, body, scope }) => {
        const input = { name, month: Number(month), day: Number(day), body, guild_ids: sentScope(scope, guilds.data).guild_ids };
        return birthdays.save(birthday?.id, input);
      }}
      {...(birthday
        ? {
            removal: {
              id: birthday.id,
              title: t('birthdays.deleteTitle', { name: birthday.name }),
              remove: () => birthdays.remove(birthday.id),
            },
          }
        : {})}
    >
      <Field
        control={form.control}
        name='name'
        label={t('birthdays.name')}
        messageValues={{ max: LIMITS.discordName }}
        rules={{ validate: nameRule }}
      >
        {(field) => <Input autoComplete='off' {...field} />}
      </Field>
      <div className='flex flex-wrap items-start gap-3'>
        <Field control={form.control} name='day' label={t('birthdays.day')} rules={{ validate: dayRule }}>
          {(field) => (
            <NativeSelect {...field}>
              <NativeSelectOption value=''>{t('birthdays.choose')}</NativeSelectOption>
              {DAYS.map((day) => (
                <NativeSelectOption key={day} value={day}>
                  {day}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          )}
        </Field>
        <Field
          control={form.control}
          name='month'
          label={t('birthdays.month')}
          rules={{ required: 'birthdays.monthRequired' satisfies MessageKey, deps: 'day' }}
        >
          {(field) => (
            <NativeSelect {...field}>
              <NativeSelectOption value=''>{t('birthdays.choose')}</NativeSelectOption>
              {MONTHS.map((month) => (
                <NativeSelectOption key={month} value={month}>
                  {formatMonth(month, language)}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          )}
        </Field>
      </div>
      <Field control={form.control} name='body' label={t('birthdays.body')} messageValues={{ max: LIMITS.message }} rules={{ validate: bodyRule }}>
        {(field) => <Textarea rows={8} {...field} />}
      </Field>
      <ScopeFormField allowAll={false} />
    </EntryEditor>
  );
}
