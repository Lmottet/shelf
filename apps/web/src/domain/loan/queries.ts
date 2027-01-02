import { useMutation, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query';

import {
  addBorrowedItem,
  deleteLoan,
  listBorrowedLoans,
  listLibraryItemLoans,
  listOwnLoans,
  returnLoan,
  startLoan,
  updateLoan,
} from '@shelf/contract';
import type { BorrowedLoan, NewLoan, OwnLoan, UpdateLoan } from '@shelf/contract/model';
import { libraryKeys, loanKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects, type MutationDeclaration } from '@/libs/invalidation';

import { librariesQuery } from '../library-item/member';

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

/**
 * Every Loan of one of your items: those you recorded on it, and one a member recorded having lent
 * you. Open ones first.
 */
export const itemLoansQuery = (itemId: string) => ({
  meta: { shows: ['loan', 'user'] as const },
  queryKey: libraryKeys.loans(itemId),
  queryFn: async ({ client, signal }: { client: QueryClient; signal: AbortSignal }) => {
    const libraries = await client.query({ ...librariesQuery, staleTime: Infinity });
    const own = libraries.find((library) => library.is_own);
    if (!own) throw new Error('No Library of yours.');
    return unwrap(listLibraryItemLoans(own.id, itemId, { signal }));
  },
});

export function useItemLoans(itemId: string) {
  return useQuery(itemLoansQuery(itemId));
}

/** The Loans naming you as borrower, as they are now. */
export function useReadBorrowed() {
  const queryClient = useQueryClient();
  return () => queryClient.query({ ...borrowedQuery, staleTime: 0 });
}

/** The open Loan of an item you borrowed, as it is now, whoever recorded it: who lent it, `null` if they have no name. */
export function useReadOpenLoan() {
  const queryClient = useQueryClient();
  return async (itemId: string): Promise<{ lenderName: string | null } | undefined> => {
    const loans = await queryClient.query({ ...itemLoansQuery(itemId), staleTime: 0 });
    const open = loans.find((loan) => loan.direction === 'received' && !loan.returned_on);
    return open && { lenderName: open.user?.display_name ?? open.name ?? null };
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
