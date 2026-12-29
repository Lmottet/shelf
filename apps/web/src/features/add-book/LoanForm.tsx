import { useEffect, useId, useRef, useState, type SubmitEvent } from 'react';

import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useHolders } from '@/domain/edition/queries';
import { today } from '@/domain/library-item/item';
import { useStartLoan } from '@/domain/loan/queries';

import { useAdded, type AddedBook } from './Added';

const OTHER = 'other';
const field = 'h-9 max-sm:h-11';

/** Who lent you a book just added, and since when. Optional, and never takes focus by itself. */
export function LoanForm({ book, isAskedFor, onClose }: Readonly<{ book: AddedBook; isAskedFor: boolean; onClose: () => void }>) {
  const { t } = useTranslation(['addBook', 'errors']);
  const id = useId();
  const { ask, lent, dirtyRef } = useAdded();
  const holders = useHolders(book.editionId);
  const start = useStartLoan(book.itemId);
  const [lender, setLender] = useState('');
  const [name, setName] = useState('');
  const [since, setSince] = useState(today);
  const [problem, setProblem] = useState<'chooseFirst' | 'nameRequired' | 'nameTooLong' | 'future' | null>(null);
  const selectRef = useRef<HTMLSelectElement>(null);
  // Those who own it and have not lent it out.
  const members = (holders.data?.owners ?? [])
    .filter((owner) => !owner.lent)
    .map(({ user }) => ({ id: user.id, name: user.display_name ?? '' }))
    .filter((member) => member.name !== '');
  const isDirty = lender !== '' || name !== '';

  useEffect(() => {
    dirtyRef.current = isDirty;
    return () => {
      dirtyRef.current = false;
    };
  }, [isDirty, dirtyRef]);

  useEffect(() => {
    if (isAskedFor) selectRef.current?.focus();
  }, [isAskedFor]);

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const typed = name.trim();
    let wrong: typeof problem = null;
    if (lender === '') wrong = 'chooseFirst';
    else if (lender === OTHER && typed === '') wrong = 'nameRequired';
    else if (lender === OTHER && typed.length > 100) wrong = 'nameTooLong';
    else if (since > today()) wrong = 'future';
    setProblem(wrong);
    start.reset();
    if (wrong) return;
    const who = lender === OTHER ? { name: typed } : { lender_id: lender };
    const shown = lender === OTHER ? typed : (members.find((member) => member.id === lender)?.name ?? '');
    start.mutate(
      // A cleared date is an unknown one.
      { ...who, ...(since && { started_on: since }) },
      {
        onSuccess: () => {
          dirtyRef.current = false;
          lent(book.itemId, shown);
          onClose();
        },
      },
    );
  };

  const failure = (problem ? t(`loan.${problem}`) : null) ?? (start.error ? t(errorMessageKey(start.error)) : null);

  return (
    <form noValidate onSubmit={submit} aria-labelledby={`${id}-title`} className='flex flex-col gap-3 rounded-lg bg-secondary p-4'>
      <p id={`${id}-title`} className='font-medium wrap-anywhere'>
        {t('whoLentBook', { title: book.title })}
      </p>
      <div className='flex flex-wrap items-end gap-3'>
        <div className='flex flex-col gap-1.5'>
          <Label htmlFor={`${id}-lender`}>{t('loan.lender')}</Label>
          <NativeSelect
            ref={selectRef}
            id={`${id}-lender`}
            className={field}
            value={lender}
            onChange={(event) => {
              setLender(event.target.value);
              setProblem(null);
            }}
          >
            <NativeSelectOption value=''>{t('loan.choose')}</NativeSelectOption>
            {members.map((member) => (
              <NativeSelectOption key={member.id} value={member.id}>
                {member.name}
              </NativeSelectOption>
            ))}
            <NativeSelectOption value={OTHER}>{t('loan.other')}</NativeSelectOption>
          </NativeSelect>
        </div>
        {lender === OTHER ? (
          <div className='flex flex-col gap-1.5'>
            <Label htmlFor={`${id}-name`}>{t('loan.name')}</Label>
            <Input
              id={`${id}-name`}
              autoComplete='off'
              className={field}
              value={name}
              onChange={(event) => {
                setName(event.target.value);
                setProblem(null);
              }}
            />
          </div>
        ) : null}
        <div className='flex flex-col gap-1.5'>
          <Label htmlFor={`${id}-since`}>{t('loan.since')}</Label>
          <Input
            id={`${id}-since`}
            type='date'
            max={today()}
            className={`tabular ${field}`}
            value={since}
            onChange={(event) => {
              setSince(event.target.value);
              setProblem(null);
            }}
          />
        </div>
        <div className='flex gap-1'>
          <Button type='submit' variant='outline' className={field} disabled={start.isPending}>
            {t('loan.save')}
          </Button>
          <Button
            type='button'
            variant='ghost'
            className={field}
            disabled={start.isPending}
            onClick={() => {
              dirtyRef.current = false;
              ask(null);
              onClose();
            }}
          >
            {t('loan.skip')}
          </Button>
        </div>
      </div>
      {failure ? <ErrorAlert>{failure}</ErrorAlert> : null}
      {holders.isError ? <LoadFailure error={holders.error} onRetry={() => void holders.refetch()} /> : null}
    </form>
  );
}
