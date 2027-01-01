import { useTranslation } from 'react-i18next';

import type { Edition, Ownership } from '@shelf/contract/model';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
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

  if (lookup.state === 'waiting' || lookup.isAsking || afresh.isPending) return <Loading />;
  if (lookup.state === 'failed') {
    return (
      <div className='flex flex-col items-start gap-3'>
        <ErrorAlert>{failed(lookup.error)}</ErrorAlert>
        <TryAgain onClick={lookup.lookAgain} />
      </div>
    );
  }

  if (lookup.state === 'not_found' || lookup.state === 'unavailable') {
    const isUnknown = lookup.state === 'not_found';
    return (
      <div className='flex flex-col items-start gap-3'>
        <p role='status'>{t(isUnknown ? 'notFound' : 'unavailable')}</p>
        <div className='flex flex-wrap items-center gap-4'>
          {isUnknown ? <ByHand isbn={isbn} label='byHand' /> : null}
          <TryAgain
            onClick={() => {
              if (isUnknown) afresh.mutate();
              else lookup.lookAgain();
            }}
          />
        </div>
        {afresh.error ? <ErrorAlert>{failed(afresh.error)}</ErrorAlert> : null}
      </div>
    );
  }

  const shown = lookup.state === 'found' ? lookup.edition : lookup.candidate;
  const edition: Edition | undefined = lookup.state === 'found' ? lookup.edition : undefined;
  const pick = (how: Ownership) => {
    if (edition) {
      book.add(edition, how);
      return;
    }
    // Confirmed first: from then on it is a book Hexbound has, and trying again only adds it. Not a
    // callback of `mutate`, which is dropped if this goes off the screen: the press still adds.
    void confirm
      .mutateAsync(isbn)
      .then((saved) => {
        book.add(saved, how);
      })
      .catch(() => {
        // Said under the buttons, from the mutation.
      });
  };

  return (
    <BookFacts book={shown} seed={edition?.id ?? isbn}>
      <Choices
        editionId={edition?.id}
        title={shown.title}
        isLendable={shown.format !== 'audio'}
        isBusy={book.isBusy || confirm.isPending}
        error={latestPress(confirm, book).error}
        onPick={pick}
        onOwnIt={book.ownIt}
      />
      {lookup.state === 'candidate' ? <ByHand isbn={isbn} label='notThis' /> : null}
    </BookFacts>
  );
}
