import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition, Ownership } from '@shelf/contract/model';
import { ApiError, errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { useConfirmLookup, useLookup, useLookupAfresh } from '@/domain/edition/queries';

import { BookFacts } from './BookFacts';
import { Choices } from './Choices';
import { useIntent } from './intent';
import { useAddBook } from './use-add-book';

const link = 'rounded-sm py-2 text-sm font-medium text-primary underline underline-offset-4 focus-ring';

function ByHand({ isbn, label }: Readonly<{ isbn: string; label: 'byHand' | 'notThis' }>) {
  const { t } = useTranslation('addBook');
  const intent = useIntent();
  return (
    <Link to='/library/add/manual' search={{ isbn: Number(isbn), as: intent }} className={link}>
      {t(label)}
    </Link>
  );
}

function TryAgain({ onClick }: Readonly<{ onClick: () => void }>) {
  const { t } = useTranslation('addBook');
  return (
    <Button variant='outline' className='max-sm:h-11' onClick={onClick}>
      {t('retry')}
    </Button>
  );
}

/** How long a refusal says to wait, in the unit a person would use. */
function useTooMany() {
  const { t } = useTranslation('addBook');
  return (seconds: number | undefined) => {
    if (seconds === undefined) return t('tooManySoon');
    return seconds < 90 ? t('tooMany_seconds', { count: seconds }) : t('tooMany_minutes', { count: Math.ceil(seconds / 60) });
  };
}

/** What a lookup of this ISBN answers, in the place of the book. */
export function LookupResult({ isbn, onAdded }: Readonly<{ isbn: string; onAdded: () => void }>) {
  const { t } = useTranslation(['addBook', 'errors']);
  const tooMany = useTooMany();
  const lookup = useLookup(isbn);
  const afresh = useLookupAfresh(isbn);
  const confirm = useConfirmLookup(isbn);
  const book = useAddBook(onAdded);

  if (lookup.isPending || lookup.isFetching || afresh.isPending) return <Loading />;
  const failed = (error: unknown) => (error instanceof ApiError && error.status === 429 ? tooMany(error.retryAfter) : t(errorMessageKey(error)));
  const result = lookup.data;
  if (!result) {
    return (
      <div className='flex flex-col items-start gap-3'>
        <ErrorAlert>{failed(lookup.error)}</ErrorAlert>
        <TryAgain onClick={() => void lookup.refetch()} />
      </div>
    );
  }

  if (result.status === 'not_found' || result.status === 'unavailable') {
    const isUnknown = result.status === 'not_found';
    return (
      <div className='flex flex-col items-start gap-3'>
        <p role='status'>{t(isUnknown ? 'notFound' : 'unavailable')}</p>
        <div className='flex flex-wrap items-center gap-4'>
          {isUnknown ? <ByHand isbn={isbn} label='byHand' /> : null}
          <TryAgain
            onClick={() => {
              if (isUnknown) afresh.mutate();
              else void lookup.refetch();
            }}
          />
        </div>
        {afresh.error ? <ErrorAlert>{failed(afresh.error)}</ErrorAlert> : null}
      </div>
    );
  }

  const shown = result.status === 'found' ? result.edition : result.candidate;
  const edition: Edition | undefined = result.status === 'found' ? result.edition : undefined;
  const pick = (how: Ownership) => {
    if (edition) {
      confirm.reset();
      book.add(edition, how);
      return;
    }
    // Confirmed first: from then on it is a book Hexbound has, and trying again only adds it.
    confirm.mutate(undefined, {
      onSuccess: (saved) => {
        book.add(saved, how);
      },
    });
  };

  return (
    <BookFacts book={shown} seed={edition?.id ?? isbn}>
      <Choices
        editionId={edition?.id}
        title={shown.title}
        isBusy={book.isBusy || confirm.isPending}
        error={book.error ?? confirm.error}
        onPick={pick}
        onOwnIt={book.ownIt}
      />
      {result.status === 'candidate' ? <ByHand isbn={isbn} label='notThis' /> : null}
    </BookFacts>
  );
}
