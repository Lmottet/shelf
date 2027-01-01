import { useEffect, useId } from 'react';

import { useMutation } from '@tanstack/react-query';

import { useForm, useFormState, useWatch } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { errorMessageKey, isWithin, LIMITS } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { DialogFooter } from '@/components/ui/dialog';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useHolders } from '@/domain/edition/queries';
import { today } from '@/domain/library-item/item';
import type { Lender } from '@/domain/library-item/take';
import { useStartLoan } from '@/domain/loan/queries';
import { useOtherMembers } from '@/domain/member/queries';
import { cn } from '@/utils/cn';

const OTHER = 'other';
const field = 'h-9 max-sm:h-11';

interface PersonLoanFormProps {
  /** `borrow`: who lent it to you, among those who own it. `lend`: whom you lend yours to. */
  way: 'borrow' | 'lend';
  editionId: string;
  /** The item lent or borrowed; absent while it is not in your Library yet, and `onChoose` answers. */
  itemId?: string;
  heading: string;
  cancel: string;
  isFocused?: boolean;
  /** Inside a dialog, which is already the box and has the title: no panel, and Save leads. */
  isPlain?: boolean;
  /** Told whether something is chosen or typed and not saved, by who decides on it beyond leaving the page. */
  onDirty?: (isDirty: boolean) => void;
  onSaved?: (name: string) => void;
  /** Saves who was chosen, in the place of recording a Loan here; a refusal is said here too. */
  onChoose?: (lender: Lender) => Promise<void>;
  onCancel: () => void;
}

interface Values {
  person: string;
  name: string;
  since: string;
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
  onChoose,
  onCancel,
}: Readonly<PersonLoanFormProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const id = useId();
  const { members, query } = usePeople(way, editionId);
  const start = useStartLoan(String(itemId));
  // What `onChoose` calls declares what it changes.
  const choose = useMutation({ meta: { modifies: [] }, mutationFn: async (lender: Lender) => onChoose?.(lender) });
  const isBusy = start.isPending || choose.isPending;
  const failure = onChoose ? choose.error : start.error;
  const form = useForm<Values>({ defaultValues: { person: '', name: '', since: today() } });
  const person = useWatch({ control: form.control, name: 'person' });
  const { isDirty } = useFormState({ control: form.control });
  const { setFocus } = form;

  // Asked in a dialog that nothing leaves the page from, and that answers to leave it: nothing to guard.
  const report = useDirty(!onChoose && isDirty);
  useEffect(() => {
    onDirty?.(isDirty);
    return () => {
      onDirty?.(false);
    };
  }, [isDirty, onDirty]);

  useEffect(() => {
    if (isFocused) setFocus('person');
  }, [isFocused, setFocus]);

  const finish = (shown: string) => {
    // What opens next may ask before this form is gone.
    report(false);
    onDirty?.(false);
    onSaved?.(shown);
  };

  const save = (values: Values) => {
    const typed = values.name.trim();
    const member = way === 'borrow' ? { lender_id: values.person } : { borrower_id: values.person };
    const who = values.person === OTHER ? { name: typed } : member;
    const shown = values.person === OTHER ? typed : (members.find((one) => one.id === values.person)?.name ?? '');
    // A cleared date is an unknown one.
    const loan = { ...who, ...(values.since && { started_on: values.since }) };
    if (onChoose) {
      choose.mutate({ loan, name: shown });
      return;
    }
    start.mutate(loan, {
      onSuccess: () => {
        finish(shown);
      },
    });
  };
  // An earlier refusal of the server is not said beside what a field now says.
  const submit = form.handleSubmit(save, () => {
    start.reset();
    choose.reset();
  });

  // Asked of someone outside the group only.
  const nameRules = {
    required: (name: string, values: Values) => values.person !== OTHER || name.trim() !== '' || 'loan.nameRequired',
    length: (name: string, values: Values) => values.person !== OTHER || isWithin(name.trim(), LIMITS.borrowerName) || 'loan.nameTooLong',
  };

  const saveButton = (
    <Button type='submit' variant={isPlain ? 'default' : 'outline'} className={field} disabled={isBusy}>
      {t('save')}
    </Button>
  );
  const cancelButton = (
    <Button
      type='button'
      variant={isPlain ? 'outline' : 'ghost'}
      className={field}
      disabled={isBusy}
      onClick={() => {
        report(false);
        onCancel();
      }}
    >
      {cancel}
    </Button>
  );

  return (
    <FieldMessagesContext value='libraryItem'>
      <Form {...form}>
        <form
          noValidate
          onSubmit={(event) => void submit(event)}
          aria-labelledby={`${id}-title`}
          className={cn('flex w-full flex-col gap-3', !isPlain && 'rounded-lg bg-secondary p-4')}
        >
          <p id={`${id}-title`} className={isPlain ? 'sr-only' : 'font-medium wrap-anywhere'}>
            {heading}
          </p>
          <div className='flex flex-wrap items-start gap-3'>
            <Field
              control={form.control}
              name='person'
              label={t(way === 'borrow' ? 'loan.lender' : 'loan.borrower')}
              rules={{ validate: (chosen) => chosen !== '' || (way === 'borrow' ? 'loan.chooseFirst' : 'loan.chooseBorrower') }}
              className='gap-1.5'
            >
              {(input) => (
                <NativeSelect className={field} {...input}>
                  <NativeSelectOption value=''>{t('loan.choose')}</NativeSelectOption>
                  {members.map((member) => (
                    <NativeSelectOption key={member.id} value={member.id}>
                      {member.name}
                    </NativeSelectOption>
                  ))}
                  <NativeSelectOption value={OTHER}>{t('loan.other')}</NativeSelectOption>
                </NativeSelect>
              )}
            </Field>
            {person === OTHER ? (
              <Field control={form.control} name='name' label={t('loan.name')} rules={{ validate: nameRules }} className='gap-1.5'>
                {(input) => <Input autoComplete='off' className={field} {...input} />}
              </Field>
            ) : null}
            <Field
              control={form.control}
              name='since'
              label={t('loan.since')}
              rules={{ validate: (since) => since <= today() || 'loan.future' }}
              className='gap-1.5'
            >
              {(input) => <Input type='date' max={today()} className={`tabular ${field}`} {...input} />}
            </Field>
            {/* Level with the controls, under their labels. */}
            {isPlain ? null : (
              <div className='flex gap-1 sm:pt-5'>
                {saveButton}
                {cancelButton}
              </div>
            )}
          </div>
          {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
          {query.isError ? <LoadFailure error={query.error} onRetry={() => void query.refetch()} /> : null}
          {/* A dialog's buttons are at its foot, Cancel first, as in every other. */}
          {isPlain ? (
            <DialogFooter>
              {cancelButton}
              {saveButton}
            </DialogFooter>
          ) : null}
        </form>
      </Form>
    </FieldMessagesContext>
  );
}
