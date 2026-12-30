import type { Control } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Format } from '@shelf/contract/model';

import { Field } from '@/components/form/Field';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { lengthFields, lengthMaximums, MAX_HOURS } from '@/domain/library-item/length';
import { useLanguage } from '@/libs/i18n';
import { bookLanguages } from '@/utils/book-languages';
import { languageName } from '@/utils/format';

import type { ManualValues } from './manual-book';

const lengthLabels = { physical: 'manual.pages', ebook: 'manual.chapters', audio: 'manual.minutes' } as const;

/** A whole number in range, or nothing typed. */
const within = (min: number, max: number, message: string) => (typed: unknown) =>
  typed === '' || (/^\d+$/.test(String(typed)) && Number(typed) >= min && Number(typed) <= max) || message;

/** What may be left out: Length, year, language and cover. */
export function OptionalFields({ control, format }: Readonly<{ control: Control<ManualValues>; format: Format }>) {
  const language = useLanguage();
  const { t } = useTranslation('addBook');
  const isAudio = format === 'audio';
  const languages = bookLanguages
    .map((code) => ({ code, name: languageName(code, language) }))
    .toSorted((a, b) => a.name.localeCompare(b.name, language));

  return (
    <fieldset className='flex flex-col gap-4'>
      <legend className='mb-4 font-serif text-2xl font-semibold'>{t('manual.optional')}</legend>
      <div className='flex flex-wrap items-start gap-4'>
        {isAudio ? (
          <Field
            control={control}
            name='hours'
            label={t('manual.hours')}
            className='w-28'
            messageValues={{ max: MAX_HOURS }}
            rules={{ validate: within(0, MAX_HOURS, 'manual.hoursRange') }}
          >
            {(field) => <Input inputMode='numeric' className='tabular' {...field} value={field.value} />}
          </Field>
        ) : null}
        <Field
          // Its rules follow the Format.
          key={lengthFields[format]}
          control={control}
          name='count'
          label={t(lengthLabels[format])}
          className='w-28'
          messageValues={{ max: lengthMaximums[format] }}
          rules={{
            validate: isAudio ? within(0, lengthMaximums.audio, 'manual.minutesRange') : within(1, lengthMaximums[format], 'manual.number'),
          }}
        >
          {(field) => <Input inputMode='numeric' className='tabular' {...field} value={field.value} />}
        </Field>
        <Field control={control} name='year' label={t('manual.year')} className='w-28' rules={{ validate: within(1, 9999, 'manual.yearInvalid') }}>
          {(field) => <Input inputMode='numeric' className='tabular' {...field} value={field.value} />}
        </Field>
        <Field control={control} name='language' label={t('manual.language')}>
          {(field) => (
            <NativeSelect {...field} value={field.value}>
              <NativeSelectOption value=''>{t('manual.noLanguage')}</NativeSelectOption>
              {languages.map(({ code, name }) => (
                <NativeSelectOption key={code} value={code}>
                  {name}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          )}
        </Field>
      </div>
      <Field
        control={control}
        name='cover'
        label={t('manual.cover')}
        rules={{ validate: (typed) => typed.trim() === '' || /^https:\/\/\S+$/.test(typed.trim()) || 'manual.coverInvalid' }}
      >
        {(field) => <Input type='url' autoComplete='off' {...field} value={field.value} />}
      </Field>
    </fieldset>
  );
}
