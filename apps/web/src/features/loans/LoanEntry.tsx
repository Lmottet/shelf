import { useEffect, useRef, useState } from 'react';

import { Link } from '@tanstack/react-router';

import { BookPlus, Undo2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { today } from '@/domain/library-item/item';
import { useAddBorrowedItem, useReturnLoan } from '@/domain/loan/queries';
import { useLanguage } from '@/libs/i18n';
import { formatDay } from '@/utils/format';

import type { LoanRow } from './rows';

export const loanTitleId = (loanId: string) => `loan-${loanId}`;

interface LoanEntryProps {
  row: LoanRow;
  isPast: boolean;
  /** The book can be taken into yours. */
  isAddable: boolean;
  onOpen: () => void;
  onReturn: () => void;
}

const status = 'rounded-sm text-sm font-medium focus-ring';

/** The person it is with, and since when or until when. */
function Whereabouts({ row, isPast }: Readonly<{ row: LoanRow; isPast: boolean }>) {
  const { t } = useTranslation('loans');
  const language = useLanguage();
  const person = row.person || t('someMember');
  let date: string | null = null;
  if (isPast && row.returned_on) date = t('returnedOn', { date: formatDay(row.returned_on, language) });
  else if (row.started_on) date = t('since', { date: formatDay(row.started_on, language) });
  return (
    <p className='tabular text-sm wrap-anywhere'>
      <span className={isPast ? undefined : 'font-medium'}>{t(row.way === 'lent' ? 'lentTo' : 'borrowedFrom', { name: person })}</span>
      {/* The dot stays with the name, and the date goes to the next line in one piece. */}
      {date ? (
        <span className='text-muted-foreground'>
          &nbsp;· <span className='whitespace-nowrap'>{date}</span>
        </span>
      ) : null}
    </p>
  );
}

/** A press on a Loan: its mutation, and where focus goes once the button is gone. */
function usePressed(isDone: boolean) {
  const [isPressed, setIsPressed] = useState(false);
  const ref = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (isPressed && isDone) ref.current?.focus();
  }, [isPressed, isDone]);
  return {
    ref,
    press: () => {
      setIsPressed(true);
    },
  };
}

/** Takes the book a member lent you into yours, then says it is there. */
function AddToBooks({ row, isAddable, onError }: Readonly<{ row: LoanRow; isAddable: boolean; onError: (error: Error | null) => void }>) {
  const { t } = useTranslation('loans');
  const add = useAddBorrowedItem();
  const [isAdded, setIsAdded] = useState(false);
  const added = usePressed(isAdded);
  if (isAdded) {
    return (
      <p ref={added.ref} tabIndex={-1} className={status}>
        {t('inBooks')}
      </p>
    );
  }
  if (!isAddable) return null;
  return (
    <Button
      variant='ghost'
      size='sm'
      // On a phone its words start where the text above does.
      className='max-sm:-ml-3 max-sm:h-11'
      disabled={add.isPending}
      aria-label={t('addBook', { title: row.edition.title })}
      onClick={() => {
        added.press();
        onError(null);
        add.mutate(row.id, {
          onSuccess: () => {
            setIsAdded(true);
          },
          onError,
        });
      }}
    >
      <BookPlus aria-hidden />
      {t('addToBooks')}
    </Button>
  );
}

/** Marks a Loan returned today, then says when it was. */
function GiveBack({ row, onReturn, onError }: Readonly<{ row: LoanRow; onReturn: () => void; onError: (error: Error | null) => void }>) {
  const { t } = useTranslation('loans');
  const language = useLanguage();
  const giveBack = useReturnLoan();
  const returned = usePressed(row.returned_on !== null);
  if (row.returned_on) {
    return (
      <p ref={returned.ref} tabIndex={-1} className={status}>
        {row.returned_on === today() ? t('returnedToday') : t('returnedWhen', { date: formatDay(row.returned_on, language) })}
      </p>
    );
  }
  const isLent = row.way === 'lent';
  const giveItBack = async () => {
    returned.press();
    onError(null);
    // Before the answer: the fresh lists must find this Loan already held in place.
    onReturn();
    try {
      await giveBack.mutateAsync(row.id);
    } catch (error) {
      onError(error as Error);
    }
  };
  return (
    <Button
      variant='outline'
      size='sm'
      className='max-sm:h-11'
      disabled={giveBack.isPending}
      aria-label={t(isLent ? 'returnedBook' : 'gaveBackBook', { title: row.edition.title })}
      onClick={() => void giveItBack()}
    >
      <Undo2 aria-hidden />
      {t(isLent ? 'returned' : 'gaveBack')}
    </Button>
  );
}

/** What can be done about a Loan, what was done, and why it could not be. */
function Actions({ row, isPast, isAddable, onReturn }: Readonly<Omit<LoanEntryProps, 'onOpen'>>) {
  const { t } = useTranslation(['loans', 'errors']);
  const [error, setError] = useState<Error | null>(null);
  return (
    <>
      {/* Empty when there is nothing to do, and then takes no room. */}
      <div className='col-start-2 flex flex-wrap items-center gap-2 empty:hidden sm:col-start-3 sm:row-start-1 sm:justify-end sm:self-center'>
        <AddToBooks row={row} isAddable={isAddable} onError={setError} />
        {isPast ? null : <GiveBack row={row} onReturn={onReturn} onError={setError} />}
      </div>
      {error ? (
        <div className='col-start-2 sm:col-span-2'>
          <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert>
        </div>
      ) : null}
    </>
  );
}

/** One Loan: the book, who has it or had it, and what can be done about it. */
export function LoanEntry({ onOpen, ...loan }: Readonly<LoanEntryProps>) {
  const { row, isPast } = loan;
  const { edition } = row;
  const { title } = edition;
  const authors = authorNames(edition.authors);

  return (
    <li className='grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-2 py-4 sm:grid-cols-[auto_minmax(0,1fr)_auto]'>
      {/* The title is the link to announce; the cover is the same one for a pointer. */}
      <Link to='/books/$editionId' params={{ editionId: edition.id }} onClick={onOpen} tabIndex={-1} aria-hidden className='row-span-2 self-start'>
        <span className='flex w-16 justify-center'>
          <Cover size={isPast ? 'xs' : 'sm'} title={title} src={edition.cover_url} seed={edition.id} />
        </span>
      </Link>
      <div className='flex min-w-0 flex-col gap-0.5'>
        <h3 className='font-serif text-base leading-snug font-semibold wrap-anywhere sm:text-lg'>
          <Link
            id={loanTitleId(row.id)}
            to='/books/$editionId'
            params={{ editionId: edition.id }}
            onClick={onOpen}
            className='rounded-sm focus-ring hover:underline'
          >
            {title}
          </Link>
        </h3>
        {authors ? <p className='text-sm wrap-anywhere text-muted-foreground'>{authors}</p> : null}
        <Whereabouts row={row} isPast={isPast} />
      </div>
      <Actions {...loan} />
    </li>
  );
}
