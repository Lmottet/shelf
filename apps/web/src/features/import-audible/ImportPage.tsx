import { useId, useState } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { BackLink } from '@/capabilities/navigation/BackLink';
import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useCheckBooks, useImportBooks, type AudibleBook, type ChosenBook, type KnownBook } from '@/domain/library-item/audible-import';

import { ExportError, readExport } from './audible-export';
import { BookRow } from './BookRow';
import { reviewOf } from './review';

const AMAZON = 'https://www.amazon.com/hz/privacy-central/data-requests/preview.html';

/** Bring the books of an Audible data export into your Library, after looking them over. */
export function ImportPage() {
  const { t } = useTranslation(['importAudible', 'errors']);
  const id = useId();
  const [books, setBooks] = useState<AudibleBook[]>([]);
  const [known, setKnown] = useState<KnownBook[]>([]);
  /** What the User ticked or unticked, by ASIN. */
  const [ticks, setTicks] = useState<Record<string, boolean>>({});
  const [declined, setDeclined] = useState<readonly string[]>([]);
  const [fileError, setFileError] = useState<'notExport' | 'missingColumn' | 'nothing' | null>(null);
  const [done, setDone] = useState(0);
  const check = useCheckBooks(setDone);
  const bring = useImportBooks(setDone);

  const read = async (file: File) => {
    setFileError(null);
    check.reset();
    bring.reset();
    setKnown([]);
    setTicks({});
    setDeclined([]);
    try {
      const found = await readExport(file);
      setBooks(found);
      if (found.length === 0) {
        setFileError('nothing');
        return;
      }
      setDone(0);
      check.mutate(found, { onSuccess: setKnown });
    } catch (error) {
      setBooks([]);
      setFileError(error instanceof ExportError ? error.key : 'notExport');
    }
  };

  // Only those looked up have something to show.
  const rows = books.slice(0, known.length).map((book, index) => {
    const one = known[index] ?? {};
    const review = reviewOf(book, one, declined.includes(book.asin));
    const isTaken = review.state === 'open' && (ticks[book.asin] ?? book.isBought);
    return { book, known: one, review, isTaken };
  });
  const chosen: ChosenBook[] = rows
    .filter((row) => row.isTaken)
    .map((row) => ({ book: row.book, editionId: row.review.isSame ? row.known.suggestion?.id : undefined }));

  const start = (which: ChosenBook[]) => {
    setDone(0);
    bring.mutate(which);
  };

  const outcome = bring.data;
  const error = check.error ?? bring.error;

  return (
    <div className='mx-auto flex w-full max-w-3xl flex-col gap-6'>
      <UnsavedChangesGuard unsaved={() => bring.isPending} warning={t('leave')} />
      <BackLink to='add' />
      <PageTitle>{t('title')}</PageTitle>
      {outcome || bring.isPending ? null : (
        <div className='flex flex-col items-start gap-3'>
          <ol className='list-decimal pl-5 text-sm'>
            <li>{t('step1')}</li>
            <li>{t('step2')}</li>
            <li>{t('step3')}</li>
          </ol>
          <a
            href={AMAZON}
            target='_blank'
            rel='noreferrer'
            className='rounded-sm touch-link text-sm font-medium text-primary underline underline-offset-4 focus-ring'
          >
            {t('amazon')}
          </a>
          <div className='flex w-full flex-col gap-1.5'>
            <Label htmlFor={id}>{t('file')}</Label>
            <Input
              id={id}
              type='file'
              accept='.zip,.csv'
              disabled={check.isPending}
              aria-describedby={`${id}-private`}
              onChange={(event) => {
                const file = event.target.files?.[0];
                if (file) void read(file);
              }}
            />
            <p id={`${id}-private`} className='text-sm text-muted-foreground'>
              {t('private')}
            </p>
          </div>
        </div>
      )}
      {fileError ? <ErrorAlert>{t(fileError)}</ErrorAlert> : null}
      {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      {check.isPending || bring.isPending ? (
        <p role='status' className='tabular text-sm'>
          {check.isPending ? t('checking', { done, total: books.length }) : t('importing', { done, total: bring.variables.length })}
        </p>
      ) : null}
      {outcome ? (
        <div className='flex flex-col items-start gap-4'>
          <p role='status'>{t('added', { count: outcome.added })}</p>
          {outcome.onLoan.length > 0 ? (
            <div className='text-sm'>
              <p>{t('onLoan')}</p>
              <ul className='list-disc pl-5'>
                {outcome.onLoan.map((title) => (
                  <li key={title}>{title}</li>
                ))}
              </ul>
            </div>
          ) : null}
          {outcome.failed.length > 0 ? (
            <div className='flex flex-col items-start gap-2 text-sm'>
              <p>{t('failed')}</p>
              <ul className='list-disc pl-5'>
                {outcome.failed.map((one) => (
                  <li key={one.asin}>
                    {one.title}: {t(errorMessageKey(one.error))}
                  </li>
                ))}
              </ul>
              <Button
                variant='outline'
                onClick={() => {
                  const asins = new Set(outcome.failed.map((one) => one.asin));
                  start(bring.variables.filter((one) => asins.has(one.book.asin)));
                }}
              >
                {t('again')}
              </Button>
            </div>
          ) : null}
          <Link to='/library' className='rounded-sm touch-link text-sm font-medium text-primary underline underline-offset-4 focus-ring'>
            {t('toLibrary')}
          </Link>
        </div>
      ) : null}
      {!outcome && !bring.isPending && rows.length > 0 ? (
        <>
          <ul>
            {rows.map((row) => (
              <BookRow
                key={row.book.asin}
                {...row}
                onTake={(isTaken) => {
                  setTicks((held) => ({ ...held, [row.book.asin]: isTaken }));
                }}
                onChange={(book) => {
                  setBooks((held) => held.map((other) => (other.asin === book.asin ? book : other)));
                }}
                onSame={(isSame) => {
                  const { asin } = row.book;
                  setDeclined((held) => (isSame ? held.filter((other) => other !== asin) : [...held, asin]));
                }}
              />
            ))}
          </ul>
          <Button
            className='sticky bottom-4 self-start'
            disabled={chosen.length === 0}
            onClick={() => {
              start(chosen);
            }}
          >
            {t('add', { count: chosen.length })}
          </Button>
        </>
      ) : null}
    </div>
  );
}
