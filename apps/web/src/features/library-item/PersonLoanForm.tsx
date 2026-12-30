import { useEffect, useId, useRef, useState, type SubmitEvent } from 'react';

import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useHolders } from '@/domain/edition/queries';
import { today } from '@/domain/library-item/item';
import { useStartLoan } from '@/domain/loan/queries';
import { useOtherMembers } from '@/domain/member/queries';
import { cn } from '@/utils/cn';

const OTHER = 'other';
const field = 'h-9 max-sm:h-11';

interface PersonLoanFormProps {
  /** `borrow`: who lent it to you, among those who own it. `lend`: whom you lend yours to. */
  way: 'borrow' | 'lend';
  editionId: string;
  itemId: string;
  heading: string;
  cancel: string;
  isFocused?: boolean;
  /** Inside a dialog, which is already the box and has the title: no panel, and Save leads. */
  isPlain?: boolean;
  /** Told whether something is chosen or typed and not saved, by who decides on it beyond leaving the page. */
  onDirty?: (isDirty: boolean) => void;
  onSaved: (name: string) => void;
  onCancel: () => void;
}

/** The members there are to choose from, and how reading them went. */
function usePeople(way: PersonLoanFormProps['way'], editionId: string) {
  const holders = useHolders(editionId);
  const others = useOtherMembers(way === 'lend');
  if (way === 'borrow') {
    // Those who own it and have not lent it out.
    const members = (holders.data?.owners ?? [])
      .filter((owner) => !owner.lent)
      .map(({ user }) => ({ id: user.id, name: user.display_name ?? '' }))
      .filter((member) => member.name !== '');
    return { members, query: holders };
  }
  const members = others.members.map((user) => ({ id: user.id, name: user.display_name }));
  return { members, query: others.query };
}

/** A Loan of yours: a member or someone outside the group, and since when. */
export function PersonLoanForm({
  way,
  editionId,
  itemId,
  heading,
  cancel,
  isFocused = false,
  isPlain = false,
  onDirty,
  onSaved,
  onCancel,
}: Readonly<PersonLoanFormProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const id = useId();
  const { members, query } = usePeople(way, editionId);
  const start = useStartLoan(itemId);
  const [person, setPerson] = useState('');
  const [name, setName] = useState('');
  const [firstSince] = useState(today);
  const [since, setSince] = useState(firstSince);
  const [problem, setProblem] = useState<'chooseFirst' | 'chooseBorrower' | 'nameRequired' | 'nameTooLong' | 'future' | null>(null);
  const selectRef = useRef<HTMLSelectElement>(null);
  const isDirty = person !== '' || name !== '' || since !== firstSince;

  const report = useDirty(isDirty);
  useEffect(() => {
    onDirty?.(isDirty);
    return () => {
      onDirty?.(false);
    };
  }, [isDirty, onDirty]);

  useEffect(() => {
    if (isFocused) selectRef.current?.focus();
  }, [isFocused]);

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const typed = name.trim();
    let wrong: typeof problem = null;
    if (person === '') wrong = way === 'borrow' ? 'chooseFirst' : 'chooseBorrower';
    else if (person === OTHER && typed === '') wrong = 'nameRequired';
    else if (person === OTHER && typed.length > 100) wrong = 'nameTooLong';
    else if (since > today()) wrong = 'future';
    setProblem(wrong);
    start.reset();
    if (wrong) return;
    const member = way === 'borrow' ? { lender_id: person } : { borrower_id: person };
    const who = person === OTHER ? { name: typed } : member;
    const shown = person === OTHER ? typed : (members.find((one) => one.id === person)?.name ?? '');
    start.mutate(
      // A cleared date is an unknown one.
      { ...who, ...(since && { started_on: since }) },
      {
        onSuccess: () => {
          // What opens next may ask before this form is gone.
          report(false);
          onDirty?.(false);
          onSaved(shown);
        },
      },
    );
  };

  const failure = (problem ? t(`loan.${problem}`) : null) ?? (start.error ? t(errorMessageKey(start.error)) : null);

  return (
    <form
      noValidate
      onSubmit={submit}
      aria-labelledby={`${id}-title`}
      className={cn('flex w-full flex-col gap-3', !isPlain && 'rounded-lg bg-secondary p-4')}
    >
      <p id={`${id}-title`} className={isPlain ? 'sr-only' : 'font-medium wrap-anywhere'}>
        {heading}
      </p>
      <div className='flex flex-wrap items-end gap-3'>
        <div className='flex flex-col gap-1.5'>
          <Label htmlFor={`${id}-person`}>{t(way === 'borrow' ? 'loan.lender' : 'loan.borrower')}</Label>
          <NativeSelect
            ref={selectRef}
            id={`${id}-person`}
            className={field}
            value={person}
            onChange={(event) => {
              setPerson(event.target.value);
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
        {person === OTHER ? (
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
          <Button type='submit' variant={isPlain ? 'default' : 'outline'} className={field} disabled={start.isPending}>
            {t('loan.save')}
          </Button>
          <Button
            type='button'
            variant='ghost'
            className={field}
            disabled={start.isPending}
            onClick={() => {
              report(false);
              onCancel();
            }}
          >
            {cancel}
          </Button>
        </div>
      </div>
      {failure ? <ErrorAlert>{failure}</ErrorAlert> : null}
      {query.isError ? <LoadFailure error={query.error} onRetry={() => void query.refetch()} /> : null}
    </form>
  );
}
