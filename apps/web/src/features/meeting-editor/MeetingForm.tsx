import { useState } from 'react';

import { Controller, useForm, useFormState, useWatch } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Meeting, MeetingChanges, NewMeeting } from '@shelf/contract/model';
import { errorMessageKey, LIMITS } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { ReferencePicker } from '@/features/reference-picker/ReferencePicker';

import { changesOf, endOf, inputOf, instantOf, isDay, isWebAddress, valuesOf, type MeetingValues } from './form-values';

/** Who hears of a save, going by the start typed. */
function WhoIsTold({ start, isNew }: Readonly<{ start: string | null; isNew: boolean }>) {
  const { t } = useTranslation('meetingEditor');
  const [openedAt] = useState(() => Date.now());
  const upcoming = isNew ? 'told.new' : 'told.changes';
  return <p className='max-w-prose text-sm text-muted-foreground'>{t(start && Date.parse(start) <= openedAt ? 'told.past' : upcoming)}</p>;
}

interface MeetingFormProps {
  /** Absent while the Meeting does not exist yet. */
  meeting?: Meeting;
  isBusy: boolean;
  error: Error | null;
  /** Whether the page is being left because of what was saved: nothing is asked then. */
  isLeaving: () => boolean;
  /** Saves; what the API then holds is what the form starts again from. */
  onSave: (input: { whole: Omit<NewMeeting, 'club_id'>; changes: MeetingChanges }) => Promise<Meeting>;
}

/** Everything an Admin sets of a Meeting, saved by one button. */
export function MeetingForm({ meeting, isBusy, error, isLeaving, onSave }: Readonly<MeetingFormProps>) {
  const { t } = useTranslation(['meetingEditor', 'errors']);
  // A read again brings what another Admin saved, without undoing what is being typed.
  const form = useForm<MeetingValues>({
    defaultValues: valuesOf(meeting),
    values: meeting && valuesOf(meeting),
    resetOptions: { keepDirtyValues: true },
  });
  const [isSaved, setIsSaved] = useState(false);
  const [date, time] = useWatch({ control: form.control, name: ['date', 'time'] });
  const { isDirty } = useFormState({ control: form.control });

  const submit = form.handleSubmit(async (values) => {
    setIsSaved(false);
    const held = form.formState.defaultValues as MeetingValues;
    const changes = meeting ? changesOf(held, values) : {};
    // Typed back to what it was: there is nothing to send.
    if (meeting && Object.keys(changes).length === 0) {
      form.reset(held);
      return;
    }
    try {
      const saved = await onSave({ whole: inputOf(values), changes });
      form.reset(valuesOf(saved));
      setIsSaved(true);
    } catch {
      // Said by the button, from the mutation.
    }
  });

  return (
    <FieldMessagesContext value='meetingEditor'>
      <Form {...form}>
        <form noValidate onSubmit={(event) => void submit(event)}>
          {/* Locked while saving: what the API answers replaces what the form holds. */}
          <fieldset className='flex min-w-0 flex-col gap-5' disabled={isBusy}>
            <fieldset className='flex flex-col gap-3'>
              <legend className='sr-only'>{t('form.when')}</legend>
              <div className='grid grid-cols-2 gap-3 sm:max-w-md'>
                <Field
                  control={form.control}
                  name='date'
                  label={t('form.date')}
                  rules={{ validate: (day) => isDay(day) || 'form.dateRequired', deps: ['endTime'] }}
                >
                  {(field) => <Input type='date' max='9999-12-31' aria-required {...field} />}
                </Field>
                <Field control={form.control} name='time' label={t('form.time')} rules={{ required: 'form.timeRequired', deps: ['endTime'] }}>
                  {(field) => <Input type='time' aria-required {...field} />}
                </Field>
                <Field
                  control={form.control}
                  name='endTime'
                  label={t('form.endTime')}
                  rules={{
                    validate: (endTime, values) => {
                      if (!endTime) return !values.endDate || 'form.endTimeRequired';
                      const start = instantOf(values.date, values.time);
                      const end = endOf(values);
                      return !start || !end || end > start || 'form.endNotAfter';
                    },
                  }}
                >
                  {(field) => <Input type='time' {...field} />}
                </Field>
                <Field
                  control={form.control}
                  name='endDate'
                  label={t('form.endDate')}
                  rules={{ validate: (day) => !day || isDay(day) || 'form.dateRequired', deps: ['endTime'] }}
                >
                  {(field) => <Input type='date' max='9999-12-31' {...field} />}
                </Field>
              </div>
              <p className='text-xs text-muted-foreground'>{t('form.paris')}</p>
            </fieldset>
            <Field control={form.control} name='place' label={t('form.place')}>
              {(field) => <Input autoComplete='off' maxLength={LIMITS.meetingPlace} {...field} />}
            </Field>
            <Field
              control={form.control}
              name='link'
              label={t('form.link')}
              rules={{ validate: (link) => !link.trim() || isWebAddress(link.trim()) || 'form.linkInvalid' }}
            >
              {(field) => <Input type='url' autoComplete='off' maxLength={LIMITS.meetingLink} {...field} />}
            </Field>
            <Controller
              control={form.control}
              name='references'
              render={({ field }) => (
                <ReferencePicker label={t('books.label')} value={field.value} onChange={field.onChange} max={LIMITS.meetingReferences} />
              )}
            />
            <Field control={form.control} name='description' label={t('form.description')}>
              {(field) => <Textarea rows={5} maxLength={LIMITS.meetingDescription} {...field} />}
            </Field>
            <div className='flex flex-col items-start gap-2'>
              {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
              <div className='flex flex-wrap items-center gap-3'>
                <Button type='submit' disabled={meeting !== undefined && !isDirty}>
                  {t('save')}
                </Button>
                <p role='status' className='text-sm'>
                  {isSaved && !isDirty ? t('form.saved') : null}
                </p>
              </div>
              <WhoIsTold start={instantOf(date, time)} isNew={meeting === undefined} />
            </div>
          </fieldset>
        </form>
      </Form>
      <UnsavedChangesGuard unsaved={() => form.formState.isDirty && !isLeaving()} />
    </FieldMessagesContext>
  );
}
