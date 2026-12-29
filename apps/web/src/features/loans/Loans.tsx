import { useState } from 'react';

import { Link } from '@tanstack/react-router';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { useBeside } from '@/capabilities/navigation/beside/Beside';
import { useReturnFocus } from '@/capabilities/navigation/beside/use-return-focus';
import { AddressInput } from '@/components/base/AddressInput';
import { EmptyState } from '@/components/feedback/EmptyState';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { useOwnItems } from '@/domain/library-item/queries';
import { useBorrowedLoans, useOwnLoans } from '@/domain/loan/queries';

import { lendButtonId, LendDialog } from './LendDialog';
import { LoanEntry, loanTitleId } from './LoanEntry';
import { LoansBeside } from './LoansBeside';
import { canAdd, groupLoans, searchLoans, type LoanRow } from './rows';

const searchId = 'loan-search';

function LendButton({ onClick }: Readonly<{ onClick: () => void }>) {
  const { t } = useTranslation('loans');
  return (
    <Button id={lendButtonId} className='max-sm:h-11' onClick={onClick}>
      {t('lend')}
    </Button>
  );
}

const idsOf = (rows: readonly LoanRow[]) => rows.map((row) => row.id);

/** A group under its heading: its Loans, or what is said when there is none. */
function Group({ title, children }: Readonly<{ title: string; children: React.ReactNode }>) {
  return (
    <section aria-label={title} className='flex flex-col gap-1'>
      <h2 className='font-serif text-2xl font-semibold tracking-tight'>{title}</h2>
      {children}
    </section>
  );
}

function Empty({ text, children }: Readonly<{ text: string; children: React.ReactNode }>) {
  return (
    <div className='flex flex-col items-start gap-3 py-4'>
      <p>{text}</p>
      {children}
    </div>
  );
}

/** The two lists of Loans. One can fail: the other still shows, and nothing is then called empty. */
function useBothLists() {
  const own = useOwnLoans();
  const borrowed = useBorrowedLoans();
  return {
    own,
    borrowed,
    isSettled: !own.isPending && !borrowed.isPending,
    failed: (own.isLoadingError ? own.error : null) ?? (borrowed.isLoadingError ? borrowed.error : null),
    retry: () => {
      void own.refetch();
      void borrowed.refetch();
    },
  };
}

/** What you lent, what you have from someone, and what came back. */
export function Loans({ q, onSearch }: Readonly<{ q: string | undefined; onSearch: (q: string | undefined) => void }>) {
  const { t } = useTranslation('loans');
  const { own, borrowed, isSettled, failed, retry } = useBothLists();
  const items = useOwnItems();
  const { keep, pick } = useBeside();
  const [isLending, setIsLending] = useState(false);

  // Returned from here: they stay where they are until the search changes or the page is left.
  const [kept, setKept] = useState<{ q: string | undefined; ids: ReadonlySet<string> }>(() => ({ q, ids: new Set() }));
  if (kept.q !== q) setKept({ q, ids: new Set() });

  const openedFrom = useReturnFocus(isSettled);

  if (!isSettled) return <Loading />;
  if (own.isLoadingError && borrowed.isLoadingError) return <LoadFailure error={own.error} onRetry={retry} />;

  const all = groupLoans(own.data ?? [], borrowed.data ?? [], kept.ids);
  const shown = searchLoans(all, q ?? '');
  const isSearching = Boolean(q?.trim());
  const isEmpty = all.lent.length + all.borrowed.length + all.history.length === 0;
  const isNoMatch = isSearching && shown.lent.length + shown.borrowed.length + shown.history.length === 0;
  const hasLent = all.lent.length > 0;

  const entry = (row: LoanRow, isPast: boolean) => (
    <LoanEntry
      key={row.id}
      row={row}
      isPast={isPast}
      isAddable={items.data !== undefined && canAdd(row, items.data)}
      onOpen={() => {
        openedFrom(loanTitleId(row.id));
        keep(<LoansBeside ids={{ lent: idsOf(shown.lent), borrowed: idsOf(shown.borrowed), history: idsOf(shown.history) }} />, '/books/');
        pick({ key: row.id, pathname: `/books/${row.edition.id}` });
      }}
      onReturn={() => {
        setKept((before) => ({ q, ids: new Set(before.ids).add(row.id) }));
      }}
    />
  );

  /** A group of what is out: hidden by a search it has nothing for, inviting when it holds nothing. */
  const out = (title: string, rows: LoanRow[], count: number, isUnknown: boolean, empty: React.ReactNode) => {
    if (rows.length === 0 && (isSearching || isUnknown)) return null;
    return <Group title={title}>{count === 0 ? empty : <ul className='flex flex-col divide-y'>{rows.map((row) => entry(row, false))}</ul>}</Group>;
  };

  return (
    <div className='flex flex-col gap-6'>
      {isEmpty && !isSearching ? null : (
        <div className='sticky top-0 z-20 -mx-2 -my-2 flex gap-2 bg-background p-2'>
          <AddressInput
            id={searchId}
            type='search'
            aria-label={t('search')}
            placeholder={t('searchHint')}
            value={q ?? ''}
            onChange={(typed) => {
              onSearch(typed || undefined);
            }}
            className='min-w-0 flex-1 max-sm:h-11 sm:w-80 sm:flex-none'
          />
          {hasLent ? (
            <LendButton
              onClick={() => {
                setIsLending(true);
              }}
            />
          ) : null}
        </div>
      )}
      {failed ? <LoadFailure error={failed} onRetry={retry} /> : null}
      {items.isError ? <LoadFailure error={items.error} onRetry={() => void items.refetch()} /> : null}
      {isNoMatch ? (
        <EmptyState message={t('noMatch')} isAnnounced>
          <Button
            variant='outline'
            className='max-sm:h-11'
            onClick={() => {
              document.querySelector<HTMLElement>(`#${searchId}`)?.focus();
              onSearch(undefined);
            }}
          >
            {t('clear')}
          </Button>
        </EmptyState>
      ) : (
        <div className='flex flex-col gap-10'>
          {out(
            t('lent'),
            shown.lent,
            all.lent.length,
            own.isLoadingError,
            <Empty text={t('emptyLent')}>
              <LendButton
                onClick={() => {
                  setIsLending(true);
                }}
              />
            </Empty>,
          )}
          {out(
            t('borrowed'),
            shown.borrowed,
            all.borrowed.length,
            // Borrowed draws on both lists.
            failed !== null,
            <Empty text={t('emptyBorrowed')}>
              <Button asChild variant='outline' className='max-sm:h-11'>
                <Link to='/library/add' search={{ as: 'borrowed' }}>
                  <Plus aria-hidden />
                  {t('add')}
                </Link>
              </Button>
            </Empty>,
          )}
          {shown.history.length > 0 ? (
            <Group title={t('history')}>
              <ul className='flex flex-col divide-y'>{shown.history.map((row) => entry(row, true))}</ul>
            </Group>
          ) : null}
        </div>
      )}
      <LendDialog
        isOpen={isLending}
        onClose={() => {
          setIsLending(false);
        }}
      />
    </div>
  );
}
