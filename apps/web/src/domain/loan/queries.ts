import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { addBorrowedItem, deleteLoan, listBorrowedLoans, listItemLoans, listOwnLoans, returnLoan, startLoan, updateLoan } from '@shelf/contract';
import type { NewLoan, UpdateLoan } from '@shelf/contract/model';
import { editionKeys, libraryKeys, loanKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

/** The Loans naming you as borrower, open ones first. */
export const borrowedQuery = {
  queryKey: loanKeys.borrowed(),
  queryFn: ({ signal }: { signal: AbortSignal }) => unwrap(listBorrowedLoans({ signal })),
};

/** Every Loan on your books, past and current. */
export function useOwnLoans() {
  return useQuery({ queryKey: loanKeys.own(), queryFn: ({ signal }) => unwrap(listOwnLoans({ signal })) });
}

/** A change to a Loan changes your Library and the list of what you borrowed. */
function useLoanRefresh() {
  const queryClient = useQueryClient();
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: loanKeys.all }),
      queryClient.invalidateQueries({ queryKey: libraryKeys.all }),
      // Who has a book, and whether their copy is out.
      queryClient.invalidateQueries({ queryKey: editionKeys.all }),
    ]);
}

/** Takes into your Library the book a member recorded having lent you. */
export function useAddBorrowedItem() {
  return useMutation({ mutationFn: (loanId: string) => unwrap(addBorrowedItem(loanId)), onSettled: useLoanRefresh() });
}

/** Records who you borrowed an item from. */
export function useStartLoan(itemId: string) {
  return useMutation({ mutationFn: (loan: NewLoan) => unwrap(startLoan(itemId, loan)), onSettled: useLoanRefresh() });
}

/** The Loans recorded on one of your items. */
export function useItemLoans(itemId: string) {
  return useQuery({ queryKey: libraryKeys.loans(itemId), queryFn: ({ signal }) => unwrap(listItemLoans(itemId, { signal })) });
}

export function useBorrowedLoans() {
  return useQuery(borrowedQuery);
}

/** Marks a Loan returned today. */
export function useReturnLoan() {
  return useMutation({ mutationFn: (loanId: string) => unwrap(returnLoan(loanId, {})), onSettled: useLoanRefresh() });
}

/** Corrects a Loan's dates or who it is with, or reopens it. */
export function useChangeLoan() {
  return useMutation({
    mutationFn: ({ loanId, change }: { loanId: string; change: UpdateLoan }) => unwrap(updateLoan(loanId, change)),
    onSettled: useLoanRefresh(),
  });
}

export function useDeleteLoan() {
  return useMutation({
    mutationFn: async (loanId: string) => {
      await unwrap(deleteLoan(loanId));
    },
    onSettled: useLoanRefresh(),
  });
}
