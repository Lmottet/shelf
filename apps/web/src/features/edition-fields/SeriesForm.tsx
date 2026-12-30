import { useId, useState, type SubmitEvent } from 'react';

import { useTranslation } from 'react-i18next';

import type { Edition, SeriesMembership } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useRemoveSeries, useSeriesSearch, useSetSeries } from '@/domain/series/queries';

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
  const failure = set.error ?? remove.error;
  const [name, setName] = useState('');
  const held = entry?.label ?? (entry?.position == null ? '' : String(entry.position));
  const [position, setPosition] = useState(held);
  const [isMissing, setIsMissing] = useState(false);
  const found = useSeriesSearch(entry ? '' : name.trim());
  useDirty(name !== '' || position !== held);

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const typed = name.trim();
    if (!entry && typed === '') {
      setIsMissing(true);
      return;
    }
    const same = found.data?.find((series) => series.name.localeCompare(typed, undefined, { sensitivity: 'accent' }) === 0);
    const place = entry && position === held ? { position: entry.position, label: entry.label } : placeOf(position.trim());
    set.mutate({ seriesId: entry?.series_id ?? same?.id, name: typed, place }, { onSuccess: onClose });
  };

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-3'>
      <div className='flex flex-wrap items-end gap-3'>
        {entry ? (
          <p className='font-medium wrap-anywhere'>{entry.name}</p>
        ) : (
          <div className='flex min-w-0 flex-1 flex-col gap-1.5'>
            <Label htmlFor={`${id}-name`}>{t('seriesName')}</Label>
            <Input
              id={`${id}-name`}
              list={`${id}-found`}
              autoFocus
              autoComplete='off'
              maxLength={500}
              className={field}
              value={name}
              onChange={(event) => {
                setName(event.target.value);
                setIsMissing(false);
              }}
            />
            <datalist id={`${id}-found`}>
              {found.data?.map((series) => (
                <option key={series.id} value={series.name} />
              ))}
            </datalist>
          </div>
        )}
        <div className='flex flex-col gap-1.5'>
          <Label htmlFor={`${id}-position`}>{t('seriesPosition')}</Label>
          <Input
            id={`${id}-position`}
            maxLength={50}
            className={`tabular w-24 ${field}`}
            value={position}
            onChange={(event) => {
              setPosition(event.target.value);
            }}
          />
        </div>
        <div className='flex gap-1'>
          <Button type='submit' variant='outline' className={field} disabled={set.isPending}>
            {t('save')}
          </Button>
          <Button type='button' variant='ghost' className={field} disabled={set.isPending} onClick={onClose}>
            {t('cancel')}
          </Button>
        </div>
      </div>
      {isMissing ? (
        <p role='alert' className='text-sm text-destructive'>
          {t('seriesRequired')}
        </p>
      ) : null}
      {entry ? (
        <div className='self-start'>
          <ConfirmDialog
            trigger={
              <Button
                type='button'
                variant='ghost'
                size='sm'
                className='max-sm:h-11'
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
  );
}
