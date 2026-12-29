import { useId, useState, type SubmitEvent } from 'react';

import { Link } from '@tanstack/react-router';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Edition, SeriesMembership } from '@shelf/contract/model';
import { formatLabelKey } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useRemoveSeries, useSeriesSearch, useSetSeries } from '@/domain/series/queries';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

import { useDirty } from './Dirty';
import { AskFirst, Failure, field, FormButtons, Section, textLink, touch, useEditing } from './Parts';
import { useWording } from './wording';

/** A number orders the Series; anything else is only how it is printed. */
function placeOf(typed: string) {
  const number = typed.replace(',', '.');
  if (typed === '') return {};
  return /^\d{1,4}(\.\d{1,2})?$/.test(number) ? { position: Number(number) } : { label: typed };
}

function SeriesForm({ edition, entry, onClose }: Readonly<{ edition: Edition; entry?: SeriesMembership; onClose: () => void }>) {
  const { t } = useTranslation('book');
  const id = useId();
  const set = useSetSeries(edition.id);
  const remove = useRemoveSeries(edition.id);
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
    <form noValidate onSubmit={submit} className='flex flex-col gap-3 rounded-lg bg-secondary p-4'>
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
        <FormButtons isBusy={set.isPending} onCancel={onClose} />
      </div>
      {isMissing ? (
        <p role='alert' className='text-sm text-destructive'>
          {t('seriesRequired')}
        </p>
      ) : null}
      {entry ? (
        <div className='self-start'>
          <AskFirst
            label={t('removeFromSeries')}
            name={t('removeSeries', { name: entry.name })}
            title={t('removeSeriesTitle', { name: entry.name })}
            description={t('removeSeriesDescription')}
            confirm={t('remove')}
            isBusy={remove.isPending}
            onConfirm={() => {
              remove.mutate(entry.series_id, { onSuccess: onClose });
            }}
          />
        </div>
      ) : null}
      <Failure error={set.error ?? remove.error} />
    </form>
  );
}

export function About({ edition }: Readonly<{ edition: Edition }>) {
  const { t } = useTranslation(['book', 'domain']);
  const language = useLanguage();
  const { length, day } = useWording();
  const { editing, open, close, opener } = useEditing();
  const facts = [
    t(formatLabelKey(edition.format)),
    length(edition),
    edition.publication_year,
    edition.language ? languageName(edition.language, language) : null,
    edition.isbn13 ? t('isbn', { isbn: edition.isbn13 }) : null,
  ].filter((fact) => fact != null);

  return (
    <Section level={2} title={t('about')}>
      {edition.series.length > 0 ? (
        <ul className='flex flex-col gap-1'>
          {edition.series.map((entry) => {
            const position = entry.label ?? entry.position;
            return (
              <li key={entry.series_id}>
                {editing === entry.series_id ? (
                  <SeriesForm edition={edition} entry={entry} onClose={close} />
                ) : (
                  <div className='flex flex-wrap items-center gap-x-3 gap-y-1'>
                    <Link to='/series/$seriesId' params={{ seriesId: entry.series_id }} className={`${textLink} wrap-anywhere max-sm:py-2`}>
                      {position == null || position === '' ? entry.name : t('seriesEntry', { name: entry.name, position })}
                    </Link>
                    <Button
                      ref={opener(entry.series_id)}
                      variant='ghost'
                      size='sm'
                      className={touch}
                      aria-label={t('correctSeries', { name: entry.name })}
                      onClick={() => {
                        open(entry.series_id);
                      }}
                    >
                      {t('correct')}
                    </Button>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      ) : null}
      {editing === 'new' ? (
        <SeriesForm edition={edition} onClose={close} />
      ) : (
        <Button
          aria-label={t('addSeries')}
          ref={opener('new')}
          variant='link'
          className={`self-start px-0 ${touch}`}
          onClick={() => {
            open('new');
          }}
        >
          <Plus aria-hidden />
          {t('short.series')}
        </Button>
      )}
      <p className='tabular text-sm wrap-anywhere text-muted-foreground'>{facts.join(' · ')}</p>
      {edition.is_manual ? <p className='text-sm text-muted-foreground'>{t('byHand')}</p> : null}
      {edition.bnf_retrieved_on ? <p className='text-sm text-muted-foreground'>{t('bnf', { date: day(edition.bnf_retrieved_on) })}</p> : null}
    </Section>
  );
}
