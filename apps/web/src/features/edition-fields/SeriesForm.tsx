import { useForm, useFormState, useWatch } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Edition, SeriesMembership } from '@shelf/contract/model';
import { errorMessageKey, LIMITS } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { DialogFooter } from '@/components/ui/dialog';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { isSameSeries, useRemoveSeries, useSeriesSearch, useSetSeries } from '@/domain/series/queries';
import { useDebounced } from '@/hooks/use-debounced';
import { cn } from '@/utils/cn';

const field = 'h-9 max-sm:h-11';

/** A number orders the Series; anything else is only how it is printed. */
function placeOf(typed: string) {
  const number = typed.replace(',', '.');
  if (typed === '') return {};
  return /^\d{1,4}(\.\d{1,2})?$/.test(number) ? { position: Number(number) } : { label: typed };
}

/** Puts the book in a Series, or says where it stands in one. */
export function SeriesForm({ edition, entry, onClose }: Readonly<{ edition: Edition; entry?: SeriesMembership; onClose: () => void }>) {
  const { t } = useTranslation(['editionFields', 'errors']);
  const set = useSetSeries(edition.id);
  const remove = useRemoveSeries(edition.id);
  const failure = latestPress(set, remove).error;
  const held = entry?.label ?? (entry?.position == null ? '' : String(entry.position));
  const form = useForm<{ name: string; position: string }>({ defaultValues: { name: '', position: held } });
  const name = useWatch({ control: form.control, name: 'name' });
  const typed = entry ? '' : name.trim();
  const settled = useDebounced(typed);
  // The last matches stay while the next are read, so that the dialog does not jump at each letter.
  const found = useSeriesSearch(settled, { keepsPrevious: true });
  // The Series already there, to be pressed: a browser's own list of suggestions shows nothing on some phones.
  const suggested = typed
    ? (found.data ?? []).filter((series) => series.name !== name && edition.series.every((held) => held.series_id !== series.id)).slice(0, 4)
    : [];
  const isKnown = (found.data ?? []).some((series) => isSameSeries(series.name, typed));
  const isRead = settled === typed && !found.isFetching;
  const isNew = typed !== '' && isRead && found.isSuccess && !isKnown;
  const isUndecided = typed !== '' && !isKnown && (!isRead || suggested.length > 0);
  const { isDirty } = useFormState({ control: form.control });
  useDirty(isDirty);

  const submit = form.handleSubmit((values) => {
    const place = entry && values.position === held ? { position: entry.position, label: entry.label } : placeOf(values.position.trim());
    set.mutate({ seriesId: entry?.series_id, name: values.name.trim(), place }, { onSuccess: onClose });
  });

  return (
    <FieldMessagesContext value='editionFields'>
      <Form {...form}>
        <form noValidate onSubmit={(event) => void submit(event)} className='flex flex-col gap-3'>
          {/* The matches come between the name and the position, on screen as for the keyboard. */}
          <div className={cn('flex gap-3', entry ? 'flex-wrap items-end' : 'flex-col items-start')}>
            {entry ? (
              <p className='font-medium wrap-anywhere'>{entry.name}</p>
            ) : (
              <div className='flex flex-col gap-2 self-stretch'>
                <Field
                  control={form.control}
                  name='name'
                  label={t('seriesName')}
                  rules={{ validate: (typed) => typed.trim() !== '' || 'seriesRequired' }}
                  className='gap-1.5'
                >
                  {(input) => (
                    <Input
                      autoFocus
                      autoComplete='off'
                      maxLength={LIMITS.name}
                      className={field}
                      {...input}
                      onKeyDown={(event) => {
                        // Enter must not make a Series of a name half typed.
                        if (isUndecided && event.key === 'Enter') event.preventDefault();
                      }}
                    />
                  )}
                </Field>
                {suggested.length > 0 ? (
                  <div className='flex flex-wrap gap-2'>
                    {suggested.map((series) => (
                      <Button
                        key={series.id}
                        type='button'
                        variant='secondary'
                        size='sm'
                        className='h-auto min-h-8 whitespace-normal max-sm:min-h-11'
                        onClick={() => {
                          form.setValue('name', series.name, { shouldDirty: true, shouldValidate: true });
                          // The button goes with the press, and the position is what is left to say.
                          form.setFocus('position');
                        }}
                      >
                        {series.name}
                      </Button>
                    ))}
                  </div>
                ) : null}
                {isNew ? (
                  <p role='status' className='text-sm text-muted-foreground'>
                    {t('newSeries')}
                  </p>
                ) : null}
              </div>
            )}
            <Field control={form.control} name='position' label={t('seriesPosition')} className='gap-1.5'>
              {(input) => <Input maxLength={LIMITS.seriesPosition} className={`tabular w-24 ${field}`} {...input} />}
            </Field>
          </div>
          {entry ? (
            <div className='self-start'>
              <ConfirmDialog
                trigger={
                  <Button
                    type='button'
                    variant='ghost'
                    size='sm'
                    isTouchSized
                    disabled={remove.isPending}
                    aria-label={t('removeSeries', { name: entry.name })}
                  >
                    {t('removeFromSeries')}
                  </Button>
                }
                title={t('removeSeriesTitle', { name: entry.name })}
                description={t('removeSeriesDescription')}
                cancel={t('cancel')}
                confirm={t('remove')}
                onConfirm={() => {
                  remove.mutate(entry.series_id, { onSuccess: onClose });
                }}
              />
            </div>
          ) : null}
          {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
          {/* Its form is a dialog's: Cancel then Save at its foot, as in every other. */}
          <DialogFooter>
            <Button type='button' variant='outline' className={field} disabled={set.isPending} onClick={onClose}>
              {t('cancel')}
            </Button>
            <Button type='submit' className={field} disabled={set.isPending}>
              {t('save')}
            </Button>
          </DialogFooter>
        </form>
      </Form>
    </FieldMessagesContext>
  );
}
