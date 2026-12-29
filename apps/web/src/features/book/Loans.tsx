import { useCallback, useId, useState, type Ref, type SubmitEvent } from 'react';

import { useQueryClient } from '@tanstack/react-query';

import { BookCheck, Bookmark, Ellipsis, Handshake, Undo2, type LucideIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { BorrowedLoan, OwnLibraryItem, OwnLoan, UpdateLoan } from '@shelf/contract/model';
import { meKeys } from '@shelf/shared';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useOwnAsOwned } from '@/domain/library-item/queries';
import { useSetOwnership } from '@/domain/library-item/record';
import {
  borrowedQuery,
  useAddBorrowedItem,
  useBorrowedLoans,
  useChangeLoan,
  useDeleteLoan,
  useItemLoans,
  useReturnLoan,
} from '@/domain/loan/queries';
import { useMemberNames } from '@/domain/member/queries';
import { PersonLoanForm } from '@/features/library-item/PersonLoanForm';

import { useDirty } from './Dirty';
import { AskFirst, DayField, Failure, field, FormButtons, Section, touch, useEditing } from './Parts';
import { useWording } from './wording';

/** A Loan of yours or to you, whoever recorded it. */
export interface LoanLine {
  id: string;
  way: 'lent' | 'borrowed';
  who: string;
  started_on?: string | null;
  returned_on?: string | null;
  /** Who it is with is yours to say: between two members, only the lender does. */
  whoCanChange: 'member-or-name' | 'name' | null;
}

const ownLine = (loan: OwnLoan): LoanLine => ({
  id: loan.id,
  way: loan.direction === 'lent' ? 'lent' : 'borrowed',
  who: loan.borrower?.display_name ?? loan.name ?? '',
  started_on: loan.started_on,
  returned_on: loan.returned_on,
  whoCanChange: loan.direction === 'lent' ? 'member-or-name' : 'name',
});

const theirLine = (loan: BorrowedLoan): LoanLine => ({
  id: loan.id,
  way: 'borrowed',
  who: loan.lender.display_name ?? '',
  started_on: loan.started_on,
  returned_on: loan.returned_on,
  whoCanChange: null,
});

/** The Loans recorded on your item, and the one a member recorded to you. */
function useLoans(item: OwnLibraryItem) {
  const own = useItemLoans(item.id);
  const borrowed = useBorrowedLoans();
  const theirs = (borrowed.data ?? []).filter((loan) => loan.borrowed_item_id === item.id);
  const lines = [...(own.data ?? []).map((loan) => ownLine(loan)), ...theirs.map((loan) => theirLine(loan))];
  return {
    lines: own.data && borrowed.data ? lines : undefined,
    error: own.error ?? borrowed.error,
    retry: () => {
      void own.refetch();
      void borrowed.refetch();
    },
  };
}

/** "I borrowed it" for a Wishlist entry: the Loan a member recorded if there is one, else from whom. */
function useBorrowWished(item: OwnLibraryItem, askWho: () => void) {
  const queryClient = useQueryClient();
  const take = useAddBorrowedItem();
  const set = useSetOwnership(item.id);
  const [isBusy, setIsBusy] = useState(false);
  const [error, setError] = useState<Error | null>(null);
  const borrow = async () => {
    setIsBusy(true);
    setError(null);
    try {
      const loans = await queryClient.query({ ...borrowedQuery, staleTime: 0 });
      const loan = loans.find((other) => other.edition.id === item.edition.id && !other.returned_on && !other.borrowed_item_id);
      if (loan) await take.mutateAsync(loan.id);
      else {
        await set.mutateAsync('borrowed');
        askWho();
      }
    } catch (error_) {
      setError(error_ as Error);
    } finally {
      setIsBusy(false);
    }
  };
  return { borrow: () => void borrow(), isBusy, error };
}

interface OwnershipProps {
  item: OwnLibraryItem;
  /** The "who lent it" form is open, as after a borrowed press. */
  isAsking: boolean;
  onAsk: (isAsking: boolean) => void;
}

/** Where the book is, in one line. Nothing to say of a book you own and have at home. */
function useWhereabouts(ownership: OwnLibraryItem['ownership'], open: LoanLine | undefined): string | null {
  const { t } = useTranslation('book');
  const { day } = useWording();
  if (open) {
    const since = day(open.started_on);
    const key = `${open.way === 'lent' ? 'lentTo' : 'borrowedFrom'}${since ? 'Since' : ''}` as const;
    return t(key, { name: open.who, date: since });
  }
  if (ownership === 'wishlist') return t('onWishlist');
  return ownership === 'borrowed' ? t('borrowed') : null;
}

function Press({
  label,
  isBusy,
  onClick,
  icon: Icon,
  ref,
}: Readonly<{ label: string; isBusy: boolean; onClick: () => void; icon?: LucideIcon; ref?: Ref<HTMLButtonElement> }>) {
  return (
    <Button ref={ref} variant='outline' size='sm' className={touch} disabled={isBusy} onClick={onClick}>
      {Icon ? <Icon aria-hidden /> : null}
      {label}
    </Button>
  );
}

interface PressesProps {
  ownership: OwnLibraryItem['ownership'];
  open: LoanLine | undefined;
  isBusy: boolean;
  formWay: 'borrow' | 'lend' | null;
  onReturn: (loanId: string) => void;
  onLend: () => void;
  onSet: (ownership: 'owned' | 'wishlist' | 'borrowed') => void;
  onAsk: () => void;
  onOwn: () => void;
  onBorrow: () => void;
  lendRef: Ref<HTMLButtonElement>;
}

/** What can be done about whose it is, given where it is. */
function Presses({ ownership, open, isBusy, formWay, onReturn, onLend, onSet, onAsk, onOwn, onBorrow, lendRef }: Readonly<PressesProps>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const press = (label: string, onClick: () => void, icon?: LucideIcon) => <Press label={label} isBusy={isBusy} onClick={onClick} icon={icon} />;
  let shown;
  if (open) {
    shown = press(
      t(open.way === 'lent' ? 'returned' : 'gaveBack'),
      () => {
        onReturn(open.id);
      },
      Undo2,
    );
  } else if (ownership === 'wishlist') {
    shown = (
      <>
        {press(
          t('libraryItem:add.gotIt'),
          () => {
            onSet('owned');
          },
          BookCheck,
        )}
        {press(t('iBorrowed'), onBorrow, Handshake)}
      </>
    );
  } else if (ownership === 'borrowed') {
    shown = (
      <>
        {formWay ? null : press(t('whoFrom'), onAsk)}
        {press(t('libraryItem:add.ownNow'), onOwn, BookCheck)}
      </>
    );
  } else if (formWay) return null;
  else {
    shown = (
      <>
        <Press ref={lendRef} label={t('lend')} icon={Handshake} isBusy={isBusy} onClick={onLend} />
        <DropdownMenu modal={false}>
          <DropdownMenuTrigger asChild>
            <Button variant='ghost' size='icon-sm' className='max-sm:size-11' disabled={isBusy} aria-label={t('changeOwnership')}>
              <Ellipsis aria-hidden />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align='start'>
            <DropdownMenuItem
              onSelect={() => {
                onSet('wishlist');
              }}
            >
              <Bookmark aria-hidden />
              {t('toWishlist')}
            </DropdownMenuItem>
            <DropdownMenuItem
              onSelect={() => {
                onSet('borrowed');
              }}
            >
              <Handshake aria-hidden />
              {t('toBorrowed')}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </>
    );
  }
  return <div className='flex flex-wrap gap-2'>{shown}</div>;
}

/** Whose the book is, and who has it now. */
export function Ownership({ item, isAsking, onAsk }: Readonly<OwnershipProps>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const loans = useLoans(item);
  const giveBack = useReturnLoan();
  const set = useSetOwnership(item.id);
  const own = useOwnAsOwned();
  const wished = useBorrowWished(item, () => {
    onAsk(true);
  });
  const lending = useEditing();
  const isLending = lending.editing === 'lend';
  const onDirty = useDirty();
  const onLoanDirty = useCallback(
    (isDirty: boolean) => {
      onDirty(isDirty);
    },
    [onDirty],
  );

  const open = loans.lines?.find((loan) => !loan.returned_on);
  const line = useWhereabouts(item.ownership, open);
  if (!loans.lines) return loans.error ? <LoadFailure error={loans.error} onRetry={loans.retry} /> : <Loading />;
  const isBusy = set.isPending || own.isPending || wished.isBusy || giveBack.isPending;
  const { ownership } = item;
  let formWay: 'borrow' | 'lend' | null = null;
  if (!open && ownership === 'borrowed' && isAsking) formWay = 'borrow';
  else if (!open && ownership === 'owned' && isLending) formWay = 'lend';
  const closeForm = () => {
    lending.close();
    onAsk(false);
  };

  return (
    <div className='flex flex-col items-start gap-2'>
      {line ? <p className='font-medium wrap-anywhere'>{line}</p> : null}
      <Presses
        ownership={ownership}
        open={open}
        isBusy={isBusy}
        formWay={formWay}
        onReturn={(loanId) => {
          giveBack.mutate(loanId);
        }}
        onLend={() => {
          lending.open('lend');
        }}
        onSet={(next) => {
          set.mutate(next, {
            onSuccess: () => {
              if (next === 'borrowed') onAsk(true);
            },
          });
        }}
        onAsk={() => {
          onAsk(true);
        }}
        onOwn={() => {
          own.mutate(item.id);
        }}
        onBorrow={wished.borrow}
        lendRef={lending.opener('lend')}
      />
      {open ? <p className='text-sm text-muted-foreground'>{t('loanOpen')}</p> : null}
      {formWay ? (
        <PersonLoanForm
          way={formWay}
          editionId={item.edition.id}
          itemId={item.id}
          heading={t(formWay === 'borrow' ? 'whoFrom' : 'lendTo')}
          cancel={t('cancel')}
          isFocused
          onDirty={onLoanDirty}
          onSaved={closeForm}
          onCancel={closeForm}
        />
      ) : null}
      <Failure error={giveBack.error ?? set.error ?? own.error ?? wished.error} />
    </div>
  );
}

const OTHER = 'other';

/** Correcting a Loan: its dates, and who it is with when that is yours to say. */
function LoanEdit({ loan, onClose }: Readonly<{ loan: LoanLine; onClose: () => void }>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const id = useId();
  const change = useChangeLoan();
  const queryClient = useQueryClient();
  const names = useMemberNames(loan.whoCanChange === 'member-or-name');
  const me = queryClient.getQueryData(meKeys.detail())?.id;
  const members = (names.data ?? []).filter((user) => user.id !== me);
  const [since, setSince] = useState(loan.started_on ?? '');
  const [back, setBack] = useState(loan.returned_on ?? '');
  const [person, setPerson] = useState<string | null>(null);
  const [name, setName] = useState(loan.who);
  const [problem, setProblem] = useState<'libraryItem:loan.nameRequired' | 'returnedBefore' | null>(null);
  const member = members.find((user) => user.display_name === loan.who)?.id;
  const picked = person ?? member ?? OTHER;
  const isTyped = loan.whoCanChange === 'name' || (picked === OTHER && loan.whoCanChange === 'member-or-name');
  useDirty(since !== (loan.started_on ?? '') || back !== (loan.returned_on ?? '') || name !== loan.who || person !== null);

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const typed = name.trim();
    if (isTyped && typed === '') {
      setProblem('libraryItem:loan.nameRequired');
      return;
    }
    if (back && since && back < since) {
      setProblem('returnedBefore');
      return;
    }
    setProblem(null);
    const update: UpdateLoan = { started_on: since || null, returned_on: back || null };
    // One of the two, and only when it changed.
    const isNewName = typed !== loan.who || person === OTHER;
    if (isTyped && isNewName) update.name = typed;
    else if (!isTyped && person !== null) update.borrower_id = person;
    change.mutate({ loanId: loan.id, change: update }, { onSuccess: onClose });
  };

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-3 rounded-lg bg-secondary p-4'>
      <div className='flex flex-wrap items-end gap-3'>
        {loan.whoCanChange === 'member-or-name' ? (
          <div className='flex flex-col gap-1.5'>
            <Label htmlFor={`${id}-person`}>{t('libraryItem:loan.borrower')}</Label>
            <NativeSelect
              id={`${id}-person`}
              className={field}
              value={picked}
              onChange={(event) => {
                setPerson(event.target.value);
              }}
            >
              {members.map((user) => (
                <NativeSelectOption key={user.id} value={user.id}>
                  {user.display_name}
                </NativeSelectOption>
              ))}
              <NativeSelectOption value={OTHER}>{t('libraryItem:loan.other')}</NativeSelectOption>
            </NativeSelect>
          </div>
        ) : null}
        {isTyped ? (
          <div className='flex flex-col gap-1.5'>
            <Label htmlFor={`${id}-name`}>{t('libraryItem:loan.name')}</Label>
            <Input
              id={`${id}-name`}
              autoComplete='off'
              maxLength={100}
              className={field}
              value={name}
              onChange={(event) => {
                setName(event.target.value);
              }}
            />
          </div>
        ) : null}
        <DayField label={t('libraryItem:loan.since')} value={since} onChange={setSince} />
        <DayField label={t('returnedOn')} value={back} onChange={setBack} />
        <FormButtons isBusy={change.isPending} onCancel={onClose} />
      </div>
      {problem ? (
        <p role='alert' className='text-sm text-destructive'>
          {t(problem)}
        </p>
      ) : null}
      <Failure error={change.error} />
    </form>
  );
}

/** Every Loan of this book, past and current. */
export function LoanHistory({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const { span } = useWording();
  const { lines } = useLoans(item);
  const remove = useDeleteLoan();
  const { editing, open, close, opener } = useEditing();
  // The block above says when they cannot be read.
  if (!lines?.length) return null;

  return (
    <Section title={t('loans')}>
      <ul className='flex flex-col divide-y'>
        {lines.map((loan) => {
          const said = t(loan.way === 'lent' ? 'lentTo' : 'borrowedFrom', { name: loan.who });
          return (
            <li key={loan.id} className='py-2'>
              {editing === loan.id ? (
                <LoanEdit loan={loan} onClose={close} />
              ) : (
                <div className='flex flex-wrap items-center justify-between gap-2'>
                  <p className='text-sm wrap-anywhere'>
                    {said}
                    <span className='tabular block text-muted-foreground'>{span(loan.started_on, loan.returned_on, !loan.returned_on)}</span>
                  </p>
                  <div className='flex gap-1 max-sm:-ml-3 sm:-mr-3'>
                    <Button
                      ref={opener(loan.id)}
                      variant='ghost'
                      size='sm'
                      className={touch}
                      aria-label={t('correctLoan', { loan: said })}
                      onClick={() => {
                        open(loan.id);
                      }}
                    >
                      {t('correct')}
                    </Button>
                    <AskFirst
                      label={t('delete')}
                      name={t('deleteLoan', { loan: said })}
                      title={t('deleteLoanTitle')}
                      description={t('deleteLoanDescription', { loan: said })}
                      confirm={t('delete')}
                      isBusy={remove.isPending}
                      onConfirm={() => {
                        remove.mutate(loan.id);
                      }}
                    />
                  </div>
                </div>
              )}
            </li>
          );
        })}
      </ul>
      <Failure error={remove.error} />
    </Section>
  );
}
