import type { BorrowedLoan, Edition, OwnLibraryItem, OwnLoan } from '@shelf/contract/model';

import { hasWords } from '@/utils/match-words';

/** A Loan as this page lists it, whoever recorded it. */
export interface LoanRow {
  id: string;
  way: 'lent' | 'borrowed';
  edition: Edition;
  /** Empty for a member who has no name to show. */
  person: string;
  started_on: string | null;
  returned_on: string | null;
  /** A member recorded it: its book can be taken into yours. */
  isFromMember: boolean;
}

const ownRow = (loan: OwnLoan): LoanRow => ({
  id: loan.id,
  way: loan.direction === 'lent' ? 'lent' : 'borrowed',
  edition: loan.edition,
  person: loan.borrower?.display_name ?? loan.name ?? '',
  started_on: loan.started_on ?? null,
  returned_on: loan.returned_on ?? null,
  isFromMember: false,
});

const theirRow = (loan: BorrowedLoan): LoanRow => ({
  id: loan.id,
  way: 'borrowed',
  edition: loan.edition,
  person: loan.lender.display_name ?? '',
  started_on: loan.started_on ?? null,
  returned_on: loan.returned_on ?? null,
  isFromMember: true,
});

export interface LoanGroups {
  lent: LoanRow[];
  borrowed: LoanRow[];
  history: LoanRow[];
}

/** Longest out first, those of unknown start last. Dates are `YYYY-MM-DD`. */
const byStart = (a: LoanRow, b: LoanRow) =>
  Number(a.started_on === null) - Number(b.started_on === null) || (a.started_on ?? '').localeCompare(b.started_on ?? '');

/** `kept` are Loans returned from here: they stay in their group instead of moving to the history. */
export function groupLoans(own: readonly OwnLoan[], borrowed: readonly BorrowedLoan[], kept: ReadonlySet<string>): LoanGroups {
  const rows = [...own.map((loan) => ownRow(loan)), ...borrowed.map((loan) => theirRow(loan))];
  const isOut = (row: LoanRow) => row.returned_on === null || kept.has(row.id);
  const out = rows.filter((row) => isOut(row)).toSorted(byStart);
  return {
    lent: out.filter((row) => row.way === 'lent'),
    borrowed: out.filter((row) => row.way === 'borrowed'),
    history: rows.filter((row) => !isOut(row)).toSorted((a, b) => (b.returned_on ?? '').localeCompare(a.returned_on ?? '')),
  };
}

/** The search is over the book's title and the person's name. */
export function searchLoans({ lent, borrowed, history }: LoanGroups, typed: string): LoanGroups {
  if (!typed.trim()) return { lent, borrowed, history };
  const isMatch = (row: LoanRow) => hasWords(typed, [row.edition.title, row.person]);
  return {
    lent: lent.filter((row) => isMatch(row)),
    borrowed: borrowed.filter((row) => isMatch(row)),
    history: history.filter((row) => isMatch(row)),
  };
}

/** A book a member lent you can be taken into yours while you neither own nor borrow it. */
export function canAdd(row: LoanRow, items: readonly OwnLibraryItem[]): boolean {
  if (!row.isFromMember) return false;
  const item = items.find((one) => one.edition.id === row.edition.id);
  return !item || item.ownership === 'wishlist';
}
