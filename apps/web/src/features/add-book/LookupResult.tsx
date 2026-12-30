import { useTranslation } from 'react-i18next';

import type { Edition, Ownership } from '@shelf/contract/model';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Loading } from '@/components/feedback/Loading';
import { useConfirmLookup, useLookup, useLookupAfresh } from '@/domain/edition/queries';

import { BookFacts } from './BookFacts';
import { ByHand } from './ByHand';
import { Choices } from './Choices';
import { useLookupFailure } from './lookup-failure';
import { TryAgain } from './TryAgain';
import { useAddBook } from './use-add-book';

/** What a lookup of this ISBN answers, in the place of the book. */
export function LookupResult({ isbn, onAdded }: Readonly<{ isbn: string; onAdded: () => void }>) {
  const { t } = useTranslation('addBook');
  const failed = useLookupFailure();
  const lookup = useLookup(isbn);
  const afresh = useLookupAfresh(isbn);
  const confirm = useConfirmLookup();
  const book = useAddBook(onAdded);

  if (lookup.isPending || lookup.isFetching || afresh.isPending) return <Loading />;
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
    confirm.mutate(isbn, {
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
