import { useId } from 'react';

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
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { useRemoveSeries, useSeriesSearch, useSetSeries } from '@/domain/series/queries';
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
  const id = useId();
  const set = useSetSeries(edition.id);
  const remove = useRemoveSeries(edition.id);
  const failure = latestPress(set, remove).error;
  const held = entry?.label ?? (entry?.position == null ? '' : String(entry.position));
  const form = useForm<{ name: string; position: string }>({ defaultValues: { name: '', position: held } });
  const name = useWatch({ control: form.control, name: 'name' });
  const found = useSeriesSearch(entry ? '' : name.trim());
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
          <div className={cn('flex flex-wrap gap-3', entry ? 'items-end' : 'items-start')}>
            {entry ? (
              <p className='font-medium wrap-anywhere'>{entry.name}</p>
            ) : (
              <>
                <Field
                  control={form.control}
                  name='name'
                  label={t('seriesName')}
                  rules={{ validate: (typed) => typed.trim() !== '' || 'seriesRequired' }}
                  className='min-w-40 flex-1 gap-1.5'
                >
                  {(input) => <Input list={`${id}-found`} autoFocus autoComplete='off' maxLength={LIMITS.name} className={field} {...input} />}
                </Field>
                <datalist id={`${id}-found`}>
                  {found.data?.map((series) => (
                    <option key={series.id} value={series.name} />
                  ))}
                </datalist>
              </>
            )}
            <Field control={form.control} name='position' label={t('seriesPosition')} className='gap-1.5'>
              {(input) => <Input maxLength={LIMITS.seriesPosition} className={`tabular w-24 ${field}`} {...input} />}
            </Field>
            {/* A new one's fields start at the top: level with their controls, under the labels. */}
            <div className={cn('flex gap-1', !entry && 'sm:pt-5')}>
              <Button type='submit' variant='outline' className={field} disabled={set.isPending}>
                {t('save')}
              </Button>
              <Button type='button' variant='ghost' className={field} disabled={set.isPending} onClick={onClose}>
                {t('cancel')}
              </Button>
            </div>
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
        </form>
      </Form>
    </FieldMessagesContext>
  );
}
