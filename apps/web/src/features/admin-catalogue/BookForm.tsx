import { useForm, useWatch, type UseFormReturn } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Edition } from '@shelf/contract/model';
import { ApiError, errorMessageKey, formatLabelKey, normalizeIsbn } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useCorrectEdition } from '@/domain/edition/queries';
import { lengthMaximums, MAX_HOURS } from '@/domain/library-item/length';
import { AuthorsField } from '@/features/edition-fields/AuthorsField';
import { useLanguage } from '@/libs/i18n';
import { bookLanguages } from '@/utils/book-languages';
import { languageName } from '@/utils/format';

import { correctionOf, valuesOf, type BookValues } from './book-values';

const formats = ['physical', 'ebook', 'audio'] as const;
/** The most Authors the API takes. */
const MOST_AUTHORS = 50;
/** The longest cover address the API takes, in bytes. */
const LONGEST_ADDRESS = 2048;

const isConflict = (error: unknown) => error instanceof ApiError && error.code === 'conflict';

/** A whole number in range, or nothing typed. */
const within = (min: number, max: number, message: string) => (value: string) =>
  value === '' || (/^\d+$/.test(value) && Number(value) >= min && Number(value) <= max) || message;

/**
 * The rules hold what is typed, not what is saved: a provider's book keeps what it came with,
 * even where nobody could type it.
 */
function rulesOf(saved: BookValues) {
  const changed = (name: 'title' | 'pages' | 'chapters' | 'year' | 'isbn' | 'cover', rule: (value: string) => string | true) => ({
    validate: (value: unknown) => value === saved[name] || rule(String(value)),
  });
  return {
    title: changed('title', (value) => {
      const title = value.trim();
      return title ? title.length <= 500 || 'book.tooLong' : 'book.titleRequired';
    }),
    pages: changed('pages', within(1, lengthMaximums.physical, 'book.number')),
    chapters: changed('chapters', within(1, lengthMaximums.ebook, 'book.number')),
    hours: { validate: (value: unknown) => value === saved.hours || within(0, MAX_HOURS, 'book.hoursRange')(String(value)) },
    minutes: {
      validate: (value: unknown, values: BookValues) => {
        if (value === saved.minutes && values.hours === saved.hours) return true;
        if (value !== saved.minutes) {
          const range = within(0, lengthMaximums.audio, 'book.minutesRange')(String(value));
          if (range !== true) return range;
        }
        const isEmpty = value === '' && values.hours === '';
        return isEmpty || Number(value) + Number(values.hours) > 0 || 'book.durationZero';
      },
    },
    year: changed('year', within(1, 9999, 'book.yearInvalid')),
    isbn: changed('isbn', (value) => value.trim() === '' || normalizeIsbn(value) !== null || 'book.invalidIsbn'),
    cover: changed('cover', (value) => {
      const address = value.trim();
      const isFine = /^https:\/\/\S+$/.test(address) && new TextEncoder().encode(address).length <= LONGEST_ADDRESS;
      return address === '' || isFine || 'book.coverInvalid';
    }),
  };
}

/** Saves what was changed, and keeps on screen what was typed while it was saved. */
function useSave(edition: Edition, form: UseFormReturn<BookValues>) {
  const correct = useCorrectEdition(edition.id);
  const save = form.handleSubmit((values) => {
    if (correct.isPending) return;
    const change = correctionOf(values, edition);
    correct.reset();
    if (Object.keys(change).length === 0) {
      form.reset(valuesOf(edition));
      return;
    }
    correct.mutate(change, {
      onSuccess: (saved) => {
        const now = form.getValues();
        form.reset(valuesOf(saved));
        for (const name of Object.keys(values) as (keyof BookValues)[]) {
          if (JSON.stringify(now[name]) !== JSON.stringify(values[name])) form.setValue(name, now[name], { shouldDirty: true });
        }
      },
      onError: (error) => {
        if (change.isbn13 !== undefined && isConflict(error)) form.setError('isbn', { message: 'book.isbnTaken' }, { shouldFocus: true });
      },
    });
  });
  return { correct, save };
}

/** Every field of a book, corrected for everyone with one Save. */
export function BookForm({ edition, form }: Readonly<{ edition: Edition; form: UseFormReturn<BookValues> }>) {
  const { t } = useTranslation(['adminCatalogue', 'domain', 'errors']);
  const language = useLanguage();
  const saved = valuesOf(edition);
  const rules = rulesOf(saved);
  const { control } = form;
  const [authors, author] = useWatch({ control, name: ['authors', 'author'] });
  const { isDirty } = form.formState;
  useDirty(isDirty);
  const { correct, save } = useSave(edition, form);
  // A language nobody can pick by hand stays offered, or saving would drop it.
  const codes = saved.language && !bookLanguages.includes(saved.language) ? [...bookLanguages, saved.language] : bookLanguages;
  const languages = codes.map((code) => ({ code, name: languageName(code, language) })).toSorted((a, b) => a.name.localeCompare(b.name, language));
  const hasTooManyAuthors = authors.length > MOST_AUTHORS;
  const isIsbnTaken = correct.variables?.isbn13 !== undefined && isConflict(correct.error);

  const number = (name: 'pages' | 'chapters' | 'hours' | 'minutes' | 'year', max: number) => (
    <Field control={control} name={name} label={t(`book.${name}`)} className='w-28' messageValues={{ max }} rules={rules[name]}>
      {(field) => <Input inputMode='numeric' autoComplete='off' className='tabular max-sm:h-11' {...field} value={field.value} />}
    </Field>
  );

  return (
    <FieldMessagesContext value={['adminCatalogue']}>
      <Form {...form}>
        <form
          noValidate
          onSubmit={(event) => {
            if (hasTooManyAuthors) event.preventDefault();
            else void save(event);
          }}
          className='flex flex-col gap-5'
        >
          <Field control={control} name='title' label={t('book.title')} rules={rules.title}>
            {(field) => <Input autoComplete='off' className='max-sm:h-11' {...field} value={field.value} />}
          </Field>
          <div className='flex flex-col gap-1.5'>
            <AuthorsField
              isOrdered
              chosen={authors}
              typed={author}
              onChange={(next) => {
                form.setValue('authors', next, { shouldDirty: true });
              }}
              onType={(next) => {
                form.setValue('author', next, { shouldDirty: true });
              }}
            />
            {hasTooManyAuthors ? (
              <p role='alert' className='text-sm text-destructive'>
                {t('book.tooManyAuthors', { max: MOST_AUTHORS })}
              </p>
            ) : null}
          </div>
          <Field control={control} name='format' label={t('book.format')}>
            {(field) => (
              <NativeSelect {...field} value={field.value}>
                {formats.map((value) => (
                  <NativeSelectOption key={value} value={value}>
                    {t(formatLabelKey(value))}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            )}
          </Field>
          <div className='flex flex-wrap items-start gap-4'>
            {number('pages', lengthMaximums.physical)}
            {number('chapters', lengthMaximums.ebook)}
            {/* One duration: the two never part. */}
            <div className='flex items-start gap-4'>
              {number('hours', MAX_HOURS)}
              {number('minutes', lengthMaximums.audio)}
            </div>
          </div>
          <div className='flex flex-wrap items-start gap-4'>
            {number('year', 9999)}
            <Field control={control} name='language' label={t('book.language')}>
              {(field) => (
                <NativeSelect {...field} value={field.value}>
                  <NativeSelectOption value=''>{t('book.noLanguage')}</NativeSelectOption>
                  {languages.map(({ code, name }) => (
                    <NativeSelectOption key={code} value={code}>
                      {name}
                    </NativeSelectOption>
                  ))}
                </NativeSelect>
              )}
            </Field>
          </div>
          {edition.is_manual ? (
            <Field control={control} name='isbn' label={t('book.isbn')} rules={rules.isbn}>
              {(field) => <Input autoComplete='off' className='tabular max-sm:h-11' {...field} value={field.value} />}
            </Field>
          ) : null}
          {edition.isbn13 && !edition.is_manual ? <p className='tabular text-sm'>{t('book.isbnShown', { isbn: edition.isbn13 })}</p> : null}
          <Field control={control} name='cover' label={t('book.cover')} rules={rules.cover}>
            {(field) => <Input type='url' autoComplete='off' className='max-sm:h-11' {...field} value={field.value} />}
          </Field>
          {/* A taken ISBN is said under its field. */}
          {!isIsbnTaken && correct.error ? <ErrorAlert>{t(errorMessageKey(correct.error))}</ErrorAlert> : null}
          <div className='flex items-center gap-3'>
            <Button type='submit' className='max-sm:h-11' disabled={correct.isPending}>
              {t('save')}
            </Button>
            <p role='status' className='text-sm text-muted-foreground'>
              {!isDirty && correct.isSuccess ? t('book.saved') : null}
            </p>
          </div>
        </form>
      </Form>
    </FieldMessagesContext>
  );
}

/** The form of a book as saved. It follows a book read again, but for what was typed. */
export function useBookForm(edition: Edition) {
  return useForm<BookValues>({ values: valuesOf(edition), resetOptions: { keepDirtyValues: true } });
}
