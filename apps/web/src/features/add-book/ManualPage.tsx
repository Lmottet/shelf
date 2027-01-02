import { useEffect, useRef, useState, type Ref } from 'react';

import { getRouteApi } from '@tanstack/react-router';

import { useForm, useFormState, useWatch } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Edition, Ownership } from '@shelf/contract/model';
import { ApiError, errorMessageKey, isWithin, LIMITS, normalizeIsbn } from '@shelf/shared';

import { BackLink } from '@/capabilities/navigation/BackLink';
import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { useCreateEdition, useEditionSearch, useFindByIsbn } from '@/domain/edition/queries';
import { AuthorsField, withAuthor } from '@/features/edition-fields/AuthorsField';
import { FormatOptions } from '@/features/edition-fields/FormatOptions';
import { AddButtons } from '@/features/library-item/AddButtons';
import { useDebounced } from '@/hooks/use-debounced';

import { BookFacts } from './BookFacts';
import { Choices } from './Choices';
import { editionOf, emptyBook, type ManualValues } from './manual-book';
import { Matches } from './Matches';
import { OptionalFields } from './OptionalFields';
import { useScanList } from './scan-list';
import { useAddBook } from './use-add-book';

const route = getRouteApi('/_authenticated/_frame/library/add/manual');

const isConflict = (error: unknown) => error instanceof ApiError && error.code === 'conflict';

function Back({ ref, isShown, onBack }: Readonly<{ ref: Ref<HTMLButtonElement>; isShown: boolean; onBack: () => void }>) {
  const { t } = useTranslation('addBook');
  if (!isShown) return null;
  return (
    <Button ref={ref} variant='ghost' onClick={onBack}>
      {t('manual.back')}
    </Button>
  );
}

function AuthorCountRefusal({ isShown }: Readonly<{ isShown: boolean }>) {
  const { t } = useTranslation('addBook');
  if (!isShown) return null;
  return (
    <p role='alert' className='text-sm text-destructive'>
      {t('manual.tooManyAuthors', { max: LIMITS.editionAuthors })}
    </p>
  );
}

/** Type in a book no provider knows, unless Hexbound has it already. */
export function ManualPage() {
  const { t } = useTranslation(['addBook', 'domain', 'errors']);
  const { isbn = '', as: intent } = route.useSearch();
  const navigate = route.useNavigate();
  const form = useForm<ManualValues>({ defaultValues: emptyBook(String(isbn)) });
  const { control } = form;
  const [title, format] = useWatch({ control, name: ['title', 'format'] });
  const [authors, author] = useWatch({ control, name: ['authors', 'author'] });
  const matches = useEditionSearch(useDebounced(title.trim()));
  const create = useCreateEdition();
  const find = useFindByIsbn();
  const [picked, setPicked] = useState<Edition | null>(null);
  const [taken, setTaken] = useState<Edition | null>(null);
  /** The book shown was just created from the form: saving the form again would create it twice. */
  const [isCreated, setIsCreated] = useState(false);
  const addedRef = useRef(false);
  const { isDirty } = useFormState({ control: form.control });
  // The form and the book picked replace each other: focus goes to what took its place.
  const backRef = useRef<HTMLButtonElement>(null);
  const wasPickedRef = useRef(false);
  const { setFocus } = form;
  useEffect(() => {
    if (picked) backRef.current?.focus();
    else if (wasPickedRef.current) setFocus('title');
    wasPickedRef.current = picked !== null;
  }, [picked, setFocus]);

  const scans = useScanList();
  // A book from the scan list comes with its choice; any other, with what the page was opened for.
  const scanned = scans.books.find((held) => held.isbn === normalizeIsbn(String(isbn)));
  const lead = scanned?.as ?? intent;

  const book = useAddBook(() => {
    addedRef.current = true;
    // Added, so no longer waiting in the scan list: under the ISBN it came with, or the one typed.
    for (const known of [String(isbn), form.getValues('isbn')]) {
      const isbn13 = normalizeIsbn(known);
      if (isbn13) scans.remove(isbn13);
    }
    void navigate({ to: '/library/add', search: { as: intent } });
  });

  /** A 409 means a book has this ISBN: it is found and offered. */
  const offerTaken = (error: unknown, typed: string) => {
    const isbn13 = normalizeIsbn(typed);
    if (!isbn13 || !isConflict(error)) return;
    find.mutate(isbn13, {
      onSuccess: ({ editions }) => {
        setTaken(editions[0] ?? null);
      },
    });
  };

  // A name still in the field counts: it is sent with the others.
  const hasTooManyAuthors = withAuthor(authors, author).length > LIMITS.editionAuthors;

  const save = (how: Ownership) =>
    form.handleSubmit((values) => {
      if (hasTooManyAuthors) return;
      create.reset();
      find.reset();
      setTaken(null);
      create.mutate(editionOf(values), {
        // Created: from here on a failed add is tried again without creating it twice.
        onSuccess: (edition) => {
          setIsCreated(true);
          setPicked(edition);
          book.add(edition, how);
        },
        onError: (error) => {
          offerTaken(error, values.isbn);
        },
      });
    });

  const isBusy = create.isPending || find.isPending || book.isBusy;
  const isTaken = isConflict(create.error);
  const found = (matches.data?.editions ?? []).slice(0, 4);

  return (
    <div className='mx-auto flex w-full max-w-xl flex-col gap-8'>
      <UnsavedChangesGuard unsaved={() => !addedRef.current && isDirty} />
      <BackLink to='add' />
      <PageTitle>{t('manualTitle')}</PageTitle>
      {picked ? (
        <div className='flex flex-col items-center gap-6 sm:items-start'>
          <BookFacts book={picked} seed={picked.id}>
            <Choices
              editionId={picked.id}
              title={picked.title}
              format={picked.format}
              isBusy={book.isBusy}
              error={book.error}
              onPick={(how) => {
                book.add(picked, how);
              }}
              onOwnIt={book.ownIt}
            />
          </BookFacts>
          <Back
            ref={backRef}
            isShown={!isCreated}
            onBack={() => {
              setPicked(null);
            }}
          />
        </div>
      ) : (
        <FieldMessagesContext value={['addBook']}>
          <Form {...form}>
            <form noValidate onSubmit={(event) => void save(lead ?? 'owned')(event)} className='flex flex-col gap-6'>
              <div className='flex flex-col gap-2'>
                <Field
                  control={control}
                  name='title'
                  label={t('manual.title')}
                  description={t('manual.titleHint')}
                  rules={{
                    validate: (typed) => {
                      const trimmed = typed.trim();
                      return trimmed ? isWithin(trimmed, LIMITS.title) || 'manual.tooLong' : 'manual.titleRequired';
                    },
                  }}
                >
                  {(field) => <Input autoComplete='off' {...field} value={field.value} />}
                </Field>
                {title.trim() && found.length > 0 ? (
                  <section aria-labelledby='matches' className='flex flex-col gap-1.5'>
                    <h2 id='matches' className='text-xs font-medium text-muted-foreground'>
                      {t('manual.matches')}
                    </h2>
                    <Matches editions={found} onPick={setPicked} />
                  </section>
                ) : null}
              </div>
              <AuthorsField
                chosen={authors}
                typed={author}
                onChange={(next) => {
                  form.setValue('authors', next, { shouldDirty: true });
                }}
                onType={(next) => {
                  form.setValue('author', next, { shouldDirty: true });
                }}
              />
              <AuthorCountRefusal isShown={hasTooManyAuthors} />
              <Field control={control} name='format' label={t('manual.format')}>
                {(field) => (
                  <NativeSelect {...field} value={field.value}>
                    <FormatOptions />
                  </NativeSelect>
                )}
              </Field>
              <Field
                control={control}
                name='isbn'
                label={t('manual.isbn')}
                rules={{ validate: (typed) => typed.trim() === '' || normalizeIsbn(typed) !== null || 'invalidIsbn' }}
              >
                {(field) => <Input autoComplete='off' className='tabular' {...field} value={field.value} />}
              </Field>
              <OptionalFields control={control} format={format} />
              <div className='flex flex-col items-center gap-3 sm:items-start'>
                <AddButtons title={title.trim()} isBusy={isBusy} isFirstSubmit lead={lead} format={format} onPick={(how) => void save(how)()} />
                {!isTaken && create.error ? <ErrorAlert>{t(errorMessageKey(create.error))}</ErrorAlert> : null}
                {isTaken ? <ErrorAlert>{t('manual.taken')}</ErrorAlert> : null}
                {find.error ? <ErrorAlert>{t(errorMessageKey(find.error))}</ErrorAlert> : null}
                {isTaken && taken ? (
                  <div className='w-full'>
                    <Matches editions={[taken]} onPick={setPicked} />
                  </div>
                ) : null}
              </div>
            </form>
          </Form>
        </FieldMessagesContext>
      )}
    </div>
  );
}
