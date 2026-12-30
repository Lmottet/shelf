import { useMutation } from '@tanstack/react-query';

import { BookCheck, Handshake, Undo2, type LucideIcon } from 'lucide-react';
import { useForm, useWatch } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { BorrowedLoan, OwnLibraryItem, OwnLoan, UpdateLoan } from '@shelf/contract/model';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { latestPress } from '@/components/feedback/latest-press';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { today } from '@/domain/library-item/item';
import { useOwnAsOwned } from '@/domain/library-item/queries';
import { useSetOwnership } from '@/domain/library-item/record';
import { useBorrowedLoans, useChangeLoan, useDeleteLoan, useItemLoans, useReturnLoan } from '@/domain/loan/queries';
import { useOtherMembers } from '@/domain/member/queries';
import { PersonLoanForm } from '@/features/library-item/PersonLoanForm';
import { isLenderUnknown, useBorrowWished } from '@/features/library-item/use-take-book';

import { AskFirst, Failure, field, filled, FormButtons, Section, touch, unlabelled, useEditing } from './Parts';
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
  /** The other side is a member, who sees it too. */
  isShared: boolean;
}

const ownLine = (loan: OwnLoan): LoanLine => ({
  id: loan.id,
  way: loan.direction === 'lent' ? 'lent' : 'borrowed',
  who: loan.borrower?.display_name ?? loan.name ?? '',
  started_on: loan.started_on,
  returned_on: loan.returned_on,
  whoCanChange: loan.direction === 'lent' ? 'member-or-name' : 'name',
  isShared: Boolean(loan.borrower),
});

const theirLine = (loan: BorrowedLoan): LoanLine => ({
  id: loan.id,
  way: 'borrowed',
  who: loan.lender.display_name ?? '',
  started_on: loan.started_on,
  returned_on: loan.returned_on,
  whoCanChange: null,
  isShared: true,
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

/** "I borrowed it" for a Wishlist entry, asking from whom when no member recorded it. */
function useBorrowPress(item: OwnLibraryItem, askWho: () => void) {
  const borrow = useBorrowWished();
  const press = useMutation({
    // What it calls declares what it changes.
    meta: { modifies: [] },
    mutationFn: () => borrow(item),
    onSuccess: ({ item: borrowed, loan }) => {
      if (isLenderUnknown(borrowed.ownership, loan)) askWho();
    },
  });
  return {
    borrow: () => {
      press.mutate();
    },
    isBusy: press.isPending,
    error: press.error,
    submittedAt: press.submittedAt,
    reset: press.reset,
  };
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

function Press({ label, isBusy, onClick, icon: Icon }: Readonly<{ label: string; isBusy: boolean; onClick: () => void; icon?: LucideIcon }>) {
  return (
    <Button variant='outline' size='sm' className={touch} disabled={isBusy} onClick={onClick}>
      {Icon ? <Icon aria-hidden /> : null}
      {label}
    </Button>
  );
}

interface PressesProps {
  ownership: OwnLibraryItem['ownership'];
  open: LoanLine | undefined;
  isBusy: boolean;
  isAsking: boolean;
  /** A Loan is recorded already, returned or not: from whom is not asked. */
  hasLoan: boolean;
  onReturn: (loanId: string) => void;
  onSet: (ownership: 'owned') => void;
  onAsk: () => void;
  onOwn: () => void;
  onBorrow: () => void;
}

/** What can be done about whose it is, given where it is. */
function Presses({ ownership, open, isBusy, isAsking, hasLoan, onReturn, onSet, onAsk, onOwn, onBorrow }: Readonly<PressesProps>) {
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
        {isAsking || hasLoan ? null : press(t('whoFrom'), onAsk)}
        {press(t('libraryItem:add.ownNow'), onOwn, BookCheck)}
      </>
    );
  } else return null;
  return <div className='flex flex-wrap gap-2'>{shown}</div>;
}

/** Whose the book is, and who has it now. */
export function Ownership({ item, isAsking, onAsk }: Readonly<OwnershipProps>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const loans = useLoans(item);
  const giveBack = useReturnLoan();
  const set = useSetOwnership(item.id);
  const own = useOwnAsOwned();
  const wished = useBorrowPress(item, () => {
    onAsk(true);
  });

  const open = loans.lines?.find((loan) => !loan.returned_on);
  const line = useWhereabouts(item.ownership, open);
  if (!loans.lines) return loans.error ? <LoadFailure error={loans.error} onRetry={loans.retry} /> : <Loading />;
  const isBusy = set.isPending || own.isPending || wished.isBusy || giveBack.isPending;
  const { ownership } = item;
  const isFromAsked = !open && ownership === 'borrowed' && isAsking;
  const closeForm = () => {
    onAsk(false);
  };

  return (
    <div className='flex flex-col items-start gap-2'>
      {line ? <p className='font-medium wrap-anywhere'>{line}</p> : null}
      <Presses
        ownership={ownership}
        open={open}
        isBusy={isBusy}
        isAsking={isFromAsked}
        hasLoan={loans.lines.length > 0}
        onReturn={(loanId) => {
          giveBack.mutate(loanId);
        }}
        onSet={(next) => {
          set.mutate(next);
        }}
        onAsk={() => {
          onAsk(true);
        }}
        onOwn={() => {
          own.mutate(item.id);
        }}
        onBorrow={() => {
          wished.borrow();
        }}
      />
      {open ? <p className='text-sm text-muted-foreground'>{t('loanOpen')}</p> : null}
      {isFromAsked ? (
        <PersonLoanForm
          way='borrow'
          editionId={item.edition.id}
          itemId={item.id}
          heading={t('whoFrom')}
          cancel={t('cancel')}
          isFocused
          onSaved={closeForm}
          onCancel={closeForm}
        />
      ) : null}
      <Failure error={latestPress(giveBack, set, own, wished).error} />
    </div>
  );
}

const OTHER = 'other';

interface LoanValues {
  since: string;
  back: string;
  /** The member picked here; empty while it is left as it was. */
  person: string;
  name: string;
}

/** Correcting a Loan: its dates, and who it is with when that is yours to say. */
function LoanEdit({ loan, onClose }: Readonly<{ loan: LoanLine; onClose: () => void }>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const change = useChangeLoan();
  const { members } = useOtherMembers(loan.whoCanChange === 'member-or-name');
  const form = useForm<LoanValues>({
    defaultValues: { since: loan.started_on ?? '', back: loan.returned_on ?? '', person: '', name: loan.who },
  });
  const person = useWatch({ control: form.control, name: 'person' });
  const member = members.find((user) => user.display_name === loan.who)?.id;
  const picked = person || (member ?? OTHER);
  const isTyped = loan.whoCanChange === 'name' || (picked === OTHER && loan.whoCanChange === 'member-or-name');
  useDirty(form.formState.isDirty);

  const submit = form.handleSubmit((values) => {
    const typed = values.name.trim();
    const update: UpdateLoan = { started_on: values.since || null, returned_on: values.back || null };
    // One of the two, and only when it changed.
    const isNewName = typed !== loan.who || values.person === OTHER;
    if (isTyped && isNewName) update.name = typed;
    else if (!isTyped && values.person !== '') update.borrower_id = values.person;
    change.mutate({ loanId: loan.id, change: update }, { onSuccess: onClose });
  });

  return (
    <FieldMessagesContext value='book'>
      <Form {...form}>
        <form noValidate onSubmit={(event) => void submit(event)} className='flex flex-col gap-3 rounded-lg bg-secondary p-4'>
          <div className='flex flex-wrap items-start gap-3'>
            {loan.whoCanChange === 'member-or-name' ? (
              <Field control={form.control} name='person' label={t('libraryItem:loan.borrower')} className='gap-1.5'>
                {(input) => (
                  <NativeSelect className={field} {...input} value={picked}>
                    {members.map((user) => (
                      <NativeSelectOption key={user.id} value={user.id}>
                        {user.display_name}
                      </NativeSelectOption>
                    ))}
                    <NativeSelectOption value={OTHER}>{t('libraryItem:loan.other')}</NativeSelectOption>
                  </NativeSelect>
                )}
              </Field>
            ) : null}
            {isTyped ? (
              <Field
                control={form.control}
                name='name'
                label={t('libraryItem:loan.name')}
                rules={{ validate: (name) => name.trim() !== '' || 'libraryItem:loan.nameRequired' }}
                className='gap-1.5'
              >
                {(input) => <Input autoComplete='off' maxLength={100} className={field} {...input} />}
              </Field>
            ) : null}
            <Field control={form.control} name='since' label={t('libraryItem:loan.since')} rules={{ deps: 'back' }} className='gap-1.5'>
              {(input) => <Input type='date' max={today()} className={`tabular ${field}`} {...input} />}
            </Field>
            <Field
              control={form.control}
              name='back'
              label={t('returnedOn')}
              rules={{ validate: (back, { since }) => !back || !since || back >= since || 'returnedBefore' }}
              className='gap-1.5'
            >
              {(input) => <Input type='date' max={today()} className={`tabular ${field}`} {...input} />}
            </Field>
            <FormButtons isBusy={change.isPending} onCancel={onClose} className={unlabelled} />
          </div>
          <Failure error={change.error} />
        </form>
      </Form>
    </FieldMessagesContext>
  );
}

/** Every Loan of this book, past and current. */
export function LoanHistory({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation(['book', 'libraryItem']);
  const { span } = useWording();
  const { lines, error, retry } = useLoans(item);
  const remove = useDeleteLoan();
  const { editing, open, close, opener } = useEditing();
  // The block above says when they cannot be read: there is none for a book of yours at home.
  const isAtHome = item.ownership === 'owned' && !item.lent;
  if (!lines && error && isAtHome) return <LoadFailure error={error} onRetry={retry} />;
  if (!lines?.length) return null;

  return (
    <Section title={t('loans')} className={filled}>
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
                      description={t(loan.isShared ? 'deleteLoanDescription' : 'deleteOwnLoanDescription', { loan: said })}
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
