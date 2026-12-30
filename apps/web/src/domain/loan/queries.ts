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

const itemLoansQuery = (itemId: string) => ({
  queryKey: libraryKeys.loans(itemId),
  queryFn: ({ signal }: { signal: AbortSignal }) => unwrap(listItemLoans(itemId, { signal })),
});

/** The Loans recorded on one of your items. */
export function useItemLoans(itemId: string) {
  return useQuery(itemLoansQuery(itemId));
}

/** The open Loan of an item you borrowed, as it is now, whoever recorded it: who lent it, `null` if they have no name. */
export function useReadOpenLoan() {
  const queryClient = useQueryClient();
  return async (itemId: string): Promise<{ lenderName: string | null } | undefined> => {
    const theirs = await queryClient.query({ ...borrowedQuery, staleTime: 0 });
    const recorded = theirs.find((loan) => loan.borrowed_item_id === itemId && !loan.returned_on);
    if (recorded) return { lenderName: recorded.lender.display_name ?? null };
    const yours = await queryClient.query({ ...itemLoansQuery(itemId), staleTime: 0 });
    const own = yours.find((loan) => loan.direction === 'received' && !loan.returned_on);
    return own && { lenderName: own.borrower?.display_name ?? own.name ?? null };
  };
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
