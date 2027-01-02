import { useState } from 'react';

import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { BackLink } from '@/capabilities/navigation/BackLink';
import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import {
  useCheckBooks,
  useFindCovers,
  useImportBooks,
  type AudibleBook,
  type ChosenBook,
  type KnownBook,
} from '@/domain/library-item/audible-import';

import { ExportError, readExport } from './audible-export';
import { Covers } from './Covers';
import { ExportPicker } from './ExportPicker';
import { ImportResult } from './ImportResult';
import { Progress } from './Progress';
import { reviewOf } from './review';
import { ReviewList } from './ReviewList';

/** Bring the books of an Audible data export into your Library, after looking them over. */
export function ImportPage() {
  const { t } = useTranslation(['importAudible', 'errors']);
  const [books, setBooks] = useState<AudibleBook[]>([]);
  const [known, setKnown] = useState<KnownBook[]>([]);
  /** What the User ticked or unticked, by ASIN. */
  const [ticks, setTicks] = useState<Record<string, boolean>>({});
  const [declined, setDeclined] = useState<readonly string[]>([]);
  /** The ASINs of those to bring in with no dates. */
  const [undated, setUndated] = useState<readonly string[]>([]);
  const [fileName, setFileName] = useState<string>();
  const [fileError, setFileError] = useState<'notExport' | 'missingColumn' | 'nothing' | null>(null);
  const [done, setDone] = useState(0);
  const check = useCheckBooks((one) => {
    setKnown((held) => [...held, one]);
  });
  const bring = useImportBooks(setDone);
  const covers = useFindCovers();

  const read = async (file: File) => {
    setFileError(null);
    check.reset();
    bring.reset();
    // One still running goes on: its books are added already.
    if (!covers.search.isPending) covers.search.reset();
    setKnown([]);
    setTicks({});
    setDeclined([]);
    setUndated([]);
    setFileName(file.name);
    try {
      const found = await readExport(file);
      setBooks(found);
      if (found.length === 0) {
        setFileError('nothing');
        return;
      }
      check.mutate(found);
    } catch (error) {
      setBooks([]);
      setFileError(error instanceof ExportError ? error.key : 'notExport');
    }
  };

  // Only those looked up have something to show.
  const rows = books.slice(0, known.length).map((read, index) => {
    const one = known[index] ?? { toRead: [] };
    const review = reviewOf(read, one, declined.includes(read.asin));
    const isUndated = review.canDropDates && undated.includes(read.asin);
    const book = isUndated ? { ...read, passes: [{}] } : read;
    const isTaken = review.state === 'open' && (ticks[book.asin] ?? book.isBought);
    const hasDates = review.canDropDates && read.passes.some((pass) => pass.finished_on !== undefined);
    return { book, known: one, review, isTaken, isUndated, hasDates };
  });
  const chosen: ChosenBook[] = rows
    .filter((row) => row.isTaken)
    .map((row) => ({ book: row.book, editionId: row.review.isSame ? row.known.suggestion?.id : undefined }));

  const start = (which: ChosenBook[]) => {
    setDone(0);
    bring.mutate(which, {
      // After the books are in, and never in their way.
      onSuccess: ({ coverless }) => {
        if (coverless.length > 0) covers.look(coverless);
      },
    });
  };
  // Imported before and still blank: a file read again offers them.
  const blank = rows.flatMap(({ known: { edition, item } }) => (item && edition?.from_audible && !edition.cover_url ? edition.id : []));

  const outcome = bring.data;
  const isReviewing = !outcome && !bring.isPending && rows.length > 0;
  const error = check.error ?? bring.error;

  return (
    <div className='mx-auto flex w-full max-w-3xl flex-col gap-6'>
      <UnsavedChangesGuard
        unsaved={() => bring.isPending || check.isPending || isReviewing}
        warning={bring.isPending ? t('leave') : t('leaveReview')}
      />
      <BackLink to='add' />
      <PageTitle>{t('title')}</PageTitle>
      {outcome || bring.isPending ? null : (
        <ExportPicker
          fileName={fileName}
          isBusy={check.isPending}
          onFile={(file) => {
            void read(file);
          }}
        />
      )}
      {fileError ? <ErrorAlert>{t(fileError)}</ErrorAlert> : null}
      {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      {check.error ? (
        <Button
          variant='outline'
          className='self-start'
          onClick={() => {
            check.mutate(books.slice(known.length));
          }}
        >
          {t('retry')}
        </Button>
      ) : null}
      {check.isPending ? (
        <Progress
          label={t('checking', { done: known.length, total: books.length })}
          value={known.length}
          max={books.length}
          hint={t('checkingHint')}
        />
      ) : null}
      {bring.isPending ? (
        <Progress label={t('importing', { done, total: bring.variables.length })} value={done} max={bring.variables.length} />
      ) : null}
      {outcome ? (
        <ImportResult
          outcome={outcome}
          onRetry={() => {
            const asins = new Set(outcome.failed.map((one) => one.asin));
            start(bring.variables.filter((one) => asins.has(one.book.asin)));
          }}
        />
      ) : null}
      <Covers search={covers.search} done={covers.done} total={covers.total} />
      {isReviewing && !check.isPending && blank.length > 0 && covers.search.isIdle ? (
        <Button
          variant='outline'
          className='self-start'
          onClick={() => {
            covers.look(blank);
          }}
        >
          {t('findCovers', { count: blank.length })}
        </Button>
      ) : null}
      {isReviewing ? (
        <>
          <ReviewList
            rows={rows}
            total={books.length}
            onTake={(asins, isTaken) => {
              setTicks((held) => ({ ...held, ...Object.fromEntries(asins.map((asin) => [asin, isTaken])) }));
            }}
            onChange={(book) => {
              // The dates taken off are kept here, to put back.
              setBooks((held) => held.map((other) => (other.asin === book.asin ? { ...book, passes: other.passes } : other)));
            }}
            onDates={(asin, isKept) => {
              setUndated((held) => (isKept ? held.filter((other) => other !== asin) : [...held, asin]));
            }}
            onSame={(asin, isSame) => {
              setDeclined((held) => (isSame ? held.filter((other) => other !== asin) : [...held, asin]));
            }}
          />
          {/* Above the tab bar, which covers the foot of the page on a phone. */}
          <div className='sticky bottom-0 border-t bg-background pt-3 pb-21 lg:pb-3'>
            <Button
              disabled={chosen.length === 0 || check.isPending}
              onClick={() => {
                start(chosen);
              }}
            >
              {t('add', { count: chosen.length })}
            </Button>
          </div>
        </>
      ) : null}
    </div>
  );
}
