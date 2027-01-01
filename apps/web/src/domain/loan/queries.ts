import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { addBorrowedItem, deleteLoan, listBorrowedLoans, listItemLoans, listOwnLoans, returnLoan, startLoan, updateLoan } from '@shelf/contract';
import type { BorrowedLoan, NewLoan, OwnLoan, UpdateLoan } from '@shelf/contract/model';
import { libraryKeys, loanKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects, type MutationDeclaration } from '@/libs/invalidation';

/** What a Loan of either side shows. */
const loanSubjects = ['loan', 'user', ...editionSubjects] as const;

/** The Loans naming you as borrower, open ones first. */
export const borrowedQuery = {
  meta: { shows: loanSubjects, editions: (loans: BorrowedLoan[]) => loans.map((loan) => loan.edition) },
  queryKey: loanKeys.borrowed(),
  queryFn: ({ signal }: { signal: AbortSignal }) => unwrap(listBorrowedLoans({ signal })),
};

/** Every Loan on your books, past and current. */
export function useOwnLoans() {
  return useQuery({
    meta: { shows: loanSubjects, editions: (loans: OwnLoan[]) => loans.map((loan) => loan.edition) },
    queryKey: loanKeys.own(),
    queryFn: ({ signal }) => unwrap(listOwnLoans({ signal })),
  });
}

/**
 * What every change to a Loan declares: it shows on the items and who holds them. Waited for, so
 * that it is on screen when the form closes.
 */
const loanChange = { modifies: ['loan'], awaited: true } as const satisfies MutationDeclaration;

/** Takes into your Library the book a member recorded having lent you. */
export function useAddBorrowedItem() {
  return useMutation({
    // It also puts the book in your Library.
    meta: { modifies: ['loan', 'library-item'], awaited: true },
    mutationFn: (loanId: string) => unwrap(addBorrowedItem(loanId)),
  });
}

/** Records who you borrowed an item from. */
export function useStartLoan(itemId: string) {
  return useMutation({ meta: loanChange, mutationFn: (loan: NewLoan) => unwrap(startLoan(itemId, loan)) });
}

/** As `useStartLoan`, for an item that is only just in your Library, so not known when the hook is called. */
export function useStartLoanOn() {
  return useMutation({ meta: loanChange, mutationFn: ({ itemId, loan }: { itemId: string; loan: NewLoan }) => unwrap(startLoan(itemId, loan)) });
}

const itemLoansQuery = (itemId: string) => ({
  meta: { shows: loanSubjects, editions: (loans: OwnLoan[]) => loans.map((loan) => loan.edition) },
  queryKey: libraryKeys.loans(itemId),
  queryFn: ({ signal }: { signal: AbortSignal }) => unwrap(listItemLoans(itemId, { signal })),
});

/** The Loans recorded on one of your items. */
export function useItemLoans(itemId: string) {
  return useQuery(itemLoansQuery(itemId));
}

/** The open Loan of an item you borrowed, as it is now, whoever recorded it: who lent it, `null` if they have no name. */
export function useReadBorrowed() {
  const queryClient = useQueryClient();
  return () => queryClient.query({ ...borrowedQuery, staleTime: 0 });
}

export function useReadOpenLoan() {
  const queryClient = useQueryClient();
  const readBorrowed = useReadBorrowed();
  return async (itemId: string): Promise<{ lenderName: string | null } | undefined> => {
    const theirs = await readBorrowed();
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
  return useMutation({ meta: loanChange, mutationFn: (loanId: string) => unwrap(returnLoan(loanId, {})) });
}

/** Corrects a Loan's dates or who it is with, or reopens it. */
export function useChangeLoan() {
  return useMutation({
    meta: loanChange,
    mutationFn: ({ loanId, change }: { loanId: string; change: UpdateLoan }) => unwrap(updateLoan(loanId, change)),
  });
}

export function useDeleteLoan() {
  return useMutation({
    meta: loanChange,
    mutationFn: async (loanId: string) => {
      await unwrap(deleteLoan(loanId));
    },
  });
}
