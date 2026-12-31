import { Plus } from 'lucide-react';
import { useForm, useFormState, useWatch } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, Quote, QuoteLocationKind } from '@shelf/contract/model';
import { isWithin, LIMITS } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { Form, FormControl, FormField, FormItem, FormLabel } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { Textarea } from '@/components/ui/textarea';
import { useAddQuote, useChangeQuote, useQuotes, useRemoveQuote } from '@/domain/library-item/record';

import { AskFirst, bare, Failure, field, filled, FormButtons, Section, touch, useEditing } from './Parts';

/** A passage as copied, with where it is and what you said of it. */
export function QuoteText({ quote }: Readonly<{ quote: Quote }>) {
  const { t } = useTranslation('book');
  const key = quote.location?.kind === 'chapter' ? 'atChapter' : 'atPage';
  const at = quote.location ? t(key, { number: quote.location.number }) : null;
  return (
    <figure className='flex flex-col gap-1'>
      <blockquote className='font-serif wrap-anywhere whitespace-pre-line italic'>{quote.text}</blockquote>
      <figcaption className='text-sm wrap-anywhere text-muted-foreground'>
        {at}
        {quote.comment ? <span className='block whitespace-pre-line'>{quote.comment}</span> : null}
      </figcaption>
    </figure>
  );
}

/** What keeps a passage from being saved. Its length counts code points, as the API does. */
const passageRules = {
  required: (typed: string) => typed.trim() !== '' || 'quoteRequired',
  length: (typed: string) => isWithin(typed.trim(), LIMITS.quote) || 'quoteTooLong',
};

/** Where in the book it is: a number, or nothing. */
const locationProblem = (number: string) =>
  number === '' || (/^\d+$/.test(number) && Number(number) >= 1 && Number(number) <= 100_000) || 'locationRange';

interface QuoteValues {
  text: string;
  kind: QuoteLocationKind;
  number: string;
  comment: string;
  spoiler: boolean;
}

function QuoteForm({ item, quote, onClose }: Readonly<{ item: OwnLibraryItem; quote?: Quote; onClose: () => void }>) {
  const { t } = useTranslation('book');
  const add = useAddQuote(item.id);
  const change = useChangeQuote(item.id);
  const form = useForm<QuoteValues>({
    defaultValues: {
      text: quote?.text ?? '',
      kind: quote?.location?.kind ?? 'page',
      number: quote?.location ? String(quote.location.number) : '',
      comment: quote?.comment ?? '',
      spoiler: quote?.spoiler ?? false,
    },
  });
  const typed = useWatch({ control: form.control, name: 'number' });
  // The kind is saved only with a number.
  const { dirtyFields } = useFormState({ control: form.control });
  useDirty(Object.keys(dirtyFields).some((name) => name !== 'kind' || typed !== ''));

  const submit = form.handleSubmit(({ text, kind, number, comment, spoiler }) => {
    const location = number === '' ? null : { kind, number: Number(number) };
    const saved = { text: text.trim(), location, comment: comment.trim() || null, spoiler };
    if (quote) change.mutate({ quoteId: quote.id, change: saved }, { onSuccess: onClose });
    else add.mutate(saved, { onSuccess: onClose });
  });

  return (
    <FieldMessagesContext value='book'>
      <Form {...form}>
        <form noValidate onSubmit={(event) => void submit(event)} className='flex flex-col gap-3 rounded-lg bg-secondary p-4'>
          <Field control={form.control} name='text' label={t('passage')} rules={{ validate: passageRules }} className='gap-1.5'>
            {(input) => <Textarea autoFocus {...input} />}
          </Field>
          <div className='flex flex-wrap items-start gap-3'>
            <Field control={form.control} name='kind' label={t('where')} className='gap-1.5'>
              {(input) => (
                <NativeSelect className={field} {...input}>
                  <NativeSelectOption value='page'>{t('page')}</NativeSelectOption>
                  <NativeSelectOption value='chapter'>{t('chapter')}</NativeSelectOption>
                </NativeSelect>
              )}
            </Field>
            <Field control={form.control} name='number' label={t('number')} rules={{ validate: locationProblem }} className='gap-1.5'>
              {(input) => (
                <Input
                  inputMode='numeric'
                  className={`tabular w-24 ${field}`}
                  {...input}
                  onChange={(event) => {
                    input.onChange(event.target.value.trim());
                  }}
                />
              )}
            </Field>
          </div>
          <Field control={form.control} name='comment' label={t('comment')} className='gap-1.5'>
            {(input) => <Textarea maxLength={20_000} className='min-h-16' {...input} />}
          </Field>
          <FormField
            control={form.control}
            name='spoiler'
            render={({ field: input }) => (
              <FormItem className='flex items-center gap-2'>
                <FormControl>
                  <Switch ref={input.ref} checked={input.value} onCheckedChange={input.onChange} onBlur={input.onBlur} />
                </FormControl>
                <FormLabel className='max-sm:py-3'>{t('spoiler')}</FormLabel>
              </FormItem>
            )}
          />
          <Failure error={add.error ?? change.error} />
          <FormButtons isBusy={add.isPending || change.isPending} onCancel={onClose} />
        </form>
      </Form>
    </FieldMessagesContext>
  );
}

export function Quotes({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation('book');
  const quotes = useQuotes(item.id);
  const remove = useRemoveQuote(item.id);
  const { editing, open, close, opener } = useEditing();

  // Nothing is offered before it is known whether there is something to show.
  if (quotes.isPending) return null;
  const isAdding = editing === 'new';
  const held = quotes.data ?? [];
  const add = (
    <Button
      aria-label={t('addQuote')}
      ref={opener('new')}
      variant='ghost'
      size='sm'
      className={held.length > 0 ? `-mr-3 ${touch}` : bare}
      onClick={() => {
        open('new');
      }}
    >
      <Plus aria-hidden />
      {t('short.quote')}
    </Button>
  );
  if (!isAdding && !quotes.isError && !remove.error && held.length === 0) return add;

  return (
    <Section title={t('quotes')} className={filled} action={isAdding ? null : add}>
      {isAdding ? <QuoteForm item={item} onClose={close} /> : null}
      {quotes.isError ? <LoadFailure error={quotes.error} onRetry={() => void quotes.refetch()} /> : null}
      {held.length > 0 ? (
        <ul className='flex flex-col divide-y'>
          {held.map((quote, index) => (
            <li key={quote.id} className='flex flex-col gap-1 py-3'>
              {editing === quote.id ? (
                <QuoteForm item={item} quote={quote} onClose={close} />
              ) : (
                <>
                  <QuoteText quote={quote} />
                  <div className='-ml-3 flex gap-1'>
                    <Button
                      ref={opener(quote.id)}
                      variant='ghost'
                      size='sm'
                      className={touch}
                      aria-label={t('correctQuote', { number: index + 1 })}
                      onClick={() => {
                        open(quote.id);
                      }}
                    >
                      {t('correct')}
                    </Button>
                    <AskFirst
                      label={t('remove')}
                      name={t('removeQuote', { number: index + 1 })}
                      title={t('removeQuoteTitle')}
                      description={t('removeQuoteDescription')}
                      confirm={t('remove')}
                      isBusy={remove.isPending}
                      onConfirm={() => {
                        remove.mutate(quote.id);
                      }}
                    />
                  </div>
                </>
              )}
            </li>
          ))}
        </ul>
      ) : null}
      <Failure error={remove.error} />
    </Section>
  );
}
