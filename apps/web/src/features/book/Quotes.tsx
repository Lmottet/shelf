import { useId, useState, type SubmitEvent } from 'react';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, Quote, QuoteLocationKind } from '@shelf/contract/model';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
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

type Problem = 'quoteRequired' | 'quoteTooLong' | 'locationRange';

/** What keeps a Quote from being saved. The passage's length counts code points, as the API does. */
function problemOf(passage: string, number: string): Problem | null {
  if (passage === '') return 'quoteRequired';
  if (Array.from(passage).length > 1000) return 'quoteTooLong';
  const isInRange = number === '' || (/^\d+$/.test(number) && Number(number) >= 1 && Number(number) <= 100_000);
  return isInRange ? null : 'locationRange';
}

function QuoteForm({ item, quote, onClose }: Readonly<{ item: OwnLibraryItem; quote?: Quote; onClose: () => void }>) {
  const { t } = useTranslation('book');
  const id = useId();
  const add = useAddQuote(item.id);
  const change = useChangeQuote(item.id);
  const [text, setText] = useState(quote?.text ?? '');
  const [kind, setKind] = useState<QuoteLocationKind>(quote?.location?.kind ?? 'page');
  const [number, setNumber] = useState(quote?.location ? String(quote.location.number) : '');
  const [comment, setComment] = useState(quote?.comment ?? '');
  const [spoiler, setSpoiler] = useState(quote?.spoiler ?? false);
  const [problem, setProblem] = useState<Problem | null>(null);
  useDirty(
    text !== (quote?.text ?? '') ||
      comment !== (quote?.comment ?? '') ||
      number !== (quote?.location ? String(quote.location.number) : '') ||
      // The kind is saved only with a number.
      (number !== '' && kind !== (quote?.location?.kind ?? 'page')) ||
      spoiler !== (quote?.spoiler ?? false),
  );

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const passage = text.trim();
    const wrong = problemOf(passage, number);
    setProblem(wrong);
    if (wrong) return;
    const location = number === '' ? null : { kind, number: Number(number) };
    const saved = { text: passage, location, comment: comment.trim() || null, spoiler };
    if (quote) change.mutate({ quoteId: quote.id, change: saved }, { onSuccess: onClose });
    else add.mutate(saved, { onSuccess: onClose });
  };

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-3 rounded-lg bg-secondary p-4'>
      <div className='flex flex-col gap-1.5'>
        <Label htmlFor={`${id}-text`}>{t('passage')}</Label>
        <Textarea
          id={`${id}-text`}
          autoFocus
          value={text}
          onChange={(event) => {
            setText(event.target.value);
          }}
        />
      </div>
      <div className='flex flex-wrap items-end gap-3'>
        <div className='flex flex-col gap-1.5'>
          <Label htmlFor={`${id}-kind`}>{t('where')}</Label>
          <NativeSelect
            id={`${id}-kind`}
            className={field}
            value={kind}
            onChange={(event) => {
              setKind(event.target.value as QuoteLocationKind);
            }}
          >
            <NativeSelectOption value='page'>{t('page')}</NativeSelectOption>
            <NativeSelectOption value='chapter'>{t('chapter')}</NativeSelectOption>
          </NativeSelect>
        </div>
        <div className='flex flex-col gap-1.5'>
          <Label htmlFor={`${id}-number`}>{t('number')}</Label>
          <Input
            id={`${id}-number`}
            inputMode='numeric'
            className={`tabular w-24 ${field}`}
            value={number}
            onChange={(event) => {
              setNumber(event.target.value.trim());
            }}
          />
        </div>
      </div>
      <div className='flex flex-col gap-1.5'>
        <Label htmlFor={`${id}-comment`}>{t('comment')}</Label>
        <Textarea
          id={`${id}-comment`}
          maxLength={20_000}
          className='min-h-16'
          value={comment}
          onChange={(event) => {
            setComment(event.target.value);
          }}
        />
      </div>
      <div className='flex items-center gap-2'>
        <Switch id={`${id}-spoiler`} checked={spoiler} onCheckedChange={setSpoiler} />
        <Label htmlFor={`${id}-spoiler`} className='max-sm:py-3'>
          {t('spoiler')}
        </Label>
      </div>
      {problem ? (
        <p role='alert' className='text-sm text-destructive'>
          {t(problem)}
        </p>
      ) : null}
      <Failure error={add.error ?? change.error} />
      <FormButtons isBusy={add.isPending || change.isPending} onCancel={onClose} />
    </form>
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
