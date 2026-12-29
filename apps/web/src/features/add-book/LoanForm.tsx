import { useCallback } from 'react';

import { useTranslation } from 'react-i18next';

import { PersonLoanForm } from '@/features/library-item/PersonLoanForm';

import { useAdded, type AddedBook } from './Added';

/** Who lent you a book just added, and since when. Optional, and never takes focus by itself. */
export function LoanForm({ book, isAskedFor, onClose }: Readonly<{ book: AddedBook; isAskedFor: boolean; onClose: () => void }>) {
  const { t } = useTranslation(['addBook', 'libraryItem']);
  const { ask, lent, dirtyRef } = useAdded();
  const onDirty = useCallback(
    (isDirty: boolean) => {
      dirtyRef.current = isDirty;
    },
    [dirtyRef],
  );

  return (
    <PersonLoanForm
      way='borrow'
      editionId={book.editionId}
      itemId={book.itemId}
      heading={t('whoLentBook', { title: book.title })}
      cancel={t('libraryItem:loan.skip')}
      isFocused={isAskedFor}
      onDirty={onDirty}
      onSaved={(name) => {
        lent(book.itemId, name);
        onClose();
      }}
      onCancel={() => {
        dirtyRef.current = false;
        ask(null);
        onClose();
      }}
    />
  );
}
