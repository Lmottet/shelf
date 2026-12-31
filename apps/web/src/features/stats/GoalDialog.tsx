import { useForm, useFormState, useWatch } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { GoalUnit, type YearGoal } from '@shelf/contract/model';
import { ApiError, errorMessageKey } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { useRefusal } from '@/components/form/use-refusal';
import { Button } from '@/components/ui/button';
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { useRemoveGoal, useSetGoal } from '@/domain/library-item/queries';

/** The API's bounds on a target. */
const maximums: Record<GoalUnit, number> = { books: 10_000, pages: 10_000_000 };

interface Values {
  unit: GoalUnit;
  target: string;
}

/** The form itself, mounted only while the dialog is open, so that each opening starts from what is saved. */
function GoalForm({ year, goal, onClose }: Readonly<{ year: number; goal: YearGoal | null; onClose: () => void }>) {
  const { t } = useTranslation(['stats', 'errors']);
  const form = useForm<Values>({ defaultValues: { unit: goal?.unit ?? 'books', target: goal ? String(goal.target) : '' } });
  const set = useSetGoal(year);
  const remove = useRemoveGoal(year);
  const isBusy = set.isPending || remove.isPending;
  const unit = useWatch({ control: form.control, name: 'unit' });
  // A refused target is said under the field; anything else by the buttons.
  const unplaced = useRefusal(
    form,
    set.error,
    (failure) => (failure instanceof ApiError && failure.code === 'validation' ? { field: 'target', message: 'goal.range' } : undefined),
    { shouldFocus: false },
  );
  const last = latestPress(set, remove).error;
  const error = last === set.error ? unplaced : last;
  const { isDirty } = useFormState({ control: form.control });

  const save = form.handleSubmit(({ unit: chosen, target }) => {
    set.mutate(
      { unit: chosen, target: Number(target) },
      {
        onSuccess: () => {
          form.reset({ unit: chosen, target });
          onClose();
        },
      },
    );
  });

  return (
    <FieldMessagesContext value='stats'>
      <UnsavedChangesGuard unsaved={() => isDirty} />
      <Form {...form}>
        <form noValidate className='flex flex-col gap-4' onSubmit={(event) => void save(event)}>
          <fieldset className='flex gap-5'>
            <legend className='mb-2 text-sm font-medium'>{t('goal.unit')}</legend>
            {Object.values(GoalUnit).map((value) => (
              <label key={value} className='flex min-h-9 cursor-pointer items-center gap-2 text-sm max-sm:min-h-11'>
                <input type='radio' value={value} className='size-4 accent-primary' {...form.register('unit')} />
                {t(value === 'books' ? 'goal.inBooks' : 'goal.inPages')}
              </label>
            ))}
          </fieldset>
          <Field
            control={form.control}
            name='target'
            label={t('goal.target')}
            messageValues={{ max: maximums[unit] }}
            rules={{
              validate: (typed) => (Number.isSafeInteger(Number(typed)) && Number(typed) >= 1 && Number(typed) <= maximums[unit]) || 'goal.range',
            }}
          >
            {(input) => <Input type='number' inputMode='numeric' isTouchSized {...input} />}
          </Field>
          {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
          <DialogFooter>
            {goal ? (
              <Button
                type='button'
                variant='ghost'
                className='text-destructive sm:mr-auto'
                isTouchSized
                disabled={isBusy}
                onClick={() => {
                  remove.mutate(undefined, {
                    onSuccess: () => {
                      form.reset();
                      onClose();
                    },
                  });
                }}
              >
                {t('goal.remove')}
              </Button>
            ) : null}
            <DialogClose asChild>
              <Button type='button' variant='outline' isTouchSized disabled={isBusy}>
                {t('cancel')}
              </Button>
            </DialogClose>
            <Button type='submit' isTouchSized disabled={isBusy}>
              {t('save')}
            </Button>
          </DialogFooter>
        </form>
      </Form>
    </FieldMessagesContext>
  );
}

export function GoalDialog({
  year,
  goal,
  isOpen,
  onClose,
  returnFocus,
}: Readonly<{ year: number; goal: YearGoal | null; isOpen: boolean; onClose: () => void; returnFocus: () => void }>) {
  const { t } = useTranslation('stats');
  return (
    <Dialog
      open={isOpen}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          returnFocus();
        }}
      >
        <DialogHeader>
          <DialogTitle>{t('goal.title', { year })}</DialogTitle>
          <DialogDescription className='sr-only'>{t('goal.description')}</DialogDescription>
        </DialogHeader>
        <GoalForm year={year} goal={goal} onClose={onClose} />
      </DialogContent>
    </Dialog>
  );
}
