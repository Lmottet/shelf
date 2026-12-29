import { useMutation, useQueryClient } from '@tanstack/react-query';

import { addBorrowedItem, listBorrowedLoans, startLoan } from '@shelf/contract';
import type { NewLoan } from '@shelf/contract/model';
import { libraryKeys, loanKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

/** The Loans naming you as borrower, open ones first. */
export const borrowedQuery = {
  queryKey: loanKeys.borrowed(),
  queryFn: ({ signal }: { signal: AbortSignal }) => unwrap(listBorrowedLoans({ signal })),
};

/** A change to a Loan changes your Library and the list of what you borrowed. */
function useLoanRefresh() {
  const queryClient = useQueryClient();
  return () => {
    void queryClient.invalidateQueries({ queryKey: loanKeys.borrowed() });
    void queryClient.invalidateQueries({ queryKey: libraryKeys.all });
  };
}

/** Takes into your Library the book a member recorded having lent you. */
export function useAddBorrowedItem() {
  return useMutation({ mutationFn: (loanId: string) => unwrap(addBorrowedItem(loanId)), onSettled: useLoanRefresh() });
}

/** Records who you borrowed an item from. */
export function useStartLoan(itemId: string) {
  return useMutation({ mutationFn: (loan: NewLoan) => unwrap(startLoan(itemId, loan)), onSettled: useLoanRefresh() });
}
