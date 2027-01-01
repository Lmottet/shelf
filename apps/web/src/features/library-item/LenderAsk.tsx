import { createContext, use, useRef, useState, type ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import type { AskLender, Lender } from '@/domain/library-item/take';

import { PersonLoanForm } from './PersonLoanForm';

const LenderContext = createContext<AskLender | null>(null);

interface Asked {
  book: Parameters<AskLender>[0];
  save: Parameters<AskLender>[1];
  answer: (lender: Lender | null) => void;
}

/**
 * "Who lent it?", asked before a book is borrowed: a borrowed book always has its Loan. One dialog
 * for every page that borrows, which outlives the button that was pressed.
 */
export function LenderProvider({ children }: Readonly<{ children: ReactNode }>) {
  const { t } = useTranslation('libraryItem');
  const [asked, setAsked] = useState<Asked | null>(null);
  const isSavingRef = useRef(false);
  const ask: AskLender = (book, save) =>
    new Promise((answer) => {
      setAsked({ book, save, answer });
    });
  const answer = (lender: Lender | null) => {
    asked?.answer(lender);
    setAsked(null);
  };
  /** Closing waits for what is being written. */
  const close = () => {
    if (!isSavingRef.current) answer(null);
  };
  const choose = async (lender: Lender) => {
    isSavingRef.current = true;
    try {
      await asked?.save(lender);
    } finally {
      isSavingRef.current = false;
    }
    answer(lender);
  };

  return (
    <LenderContext value={ask}>
      {children}
      <Dialog
        open={asked !== null}
        onOpenChange={(isOpen) => {
          if (!isOpen) close();
        }}
      >
        {asked ? (
          <DialogContent>
            <DialogHeader>
              <DialogTitle>{t('loan.askTitle')}</DialogTitle>
              <DialogDescription>{asked.book.title}</DialogDescription>
            </DialogHeader>
            <PersonLoanForm
              key={asked.book.editionId}
              way='borrow'
              isPlain
              editionId={asked.book.editionId}
              heading={t('loan.askTitle')}
              cancel={t('cancel')}
              onChoose={choose}
              onCancel={close}
            />
          </DialogContent>
        ) : null}
      </Dialog>
    </LenderContext>
  );
}

export function useAskLender(): AskLender {
  const ask = use(LenderContext);
  if (!ask) throw new Error('useAskLender needs a LenderProvider');
  return ask;
}
