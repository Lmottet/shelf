import { Fragment, useId, useState, type SubmitEvent } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition, SeriesMembership } from '@shelf/contract/model';
import { formatLabelKey } from '@shelf/shared';

import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useRemoveSeries, useSeriesSearch, useSetSeries } from '@/domain/series/queries';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

import { useDirty } from './Dirty';
import { AskFirst, Failure, field, FormButtons, textLink } from './Parts';
import { useWording } from './wording';

/** A number orders the Series; anything else is only how it is printed. */
function placeOf(typed: string) {
  const number = typed.replace(',', '.');
  if (typed === '') return {};
  return /^\d{1,4}(\.\d{1,2})?$/.test(number) ? { position: Number(number) } : { label: typed };
}

/** Puts the book in a Series, or says where it stands in one. */
export function SeriesForm({ edition, entry, onClose }: Readonly<{ edition: Edition; entry?: SeriesMembership; onClose: () => void }>) {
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

/** What the book is: its title, who wrote it, its Series and its facts. Changing any of it is in "Actions". */
export function Identity({ edition }: Readonly<{ edition: Edition }>) {
  const { t } = useTranslation(['book', 'domain']);
  const language = useLanguage();
  const { length, day } = useWording();
  const facts = [
    t(formatLabelKey(edition.format)),
    length(edition),
    edition.publication_year,
    edition.language ? languageName(edition.language, language) : null,
    edition.isbn13 ? t('isbn', { isbn: edition.isbn13 }) : null,
  ].filter((fact) => fact != null);

  return (
    <div className='flex min-w-0 flex-col gap-1.5'>
      <h1 className='text-2xl leading-tight font-semibold tracking-tight text-balance wrap-anywhere @xl:text-3xl'>{edition.title}</h1>
      {/* One line where it fits, and it wraps where it does not. */}
      <div className='flex flex-wrap items-baseline gap-x-4 gap-y-1'>
        {edition.authors.length > 0 ? (
          <p className='wrap-anywhere'>
            {edition.authors.map((author, index) => (
              <Fragment key={author.id}>
                {index > 0 ? ', ' : null}
                <Link to='/authors/$authorId' params={{ authorId: author.id }} className={textLink}>
                  {author.name}
                </Link>
              </Fragment>
            ))}
          </p>
        ) : null}
        {edition.series.map((entry) => {
          const position = entry.label ?? entry.position;
          return (
            <Link
              key={entry.series_id}
              to='/series/$seriesId'
              params={{ seriesId: entry.series_id }}
              className={`${textLink} text-sm wrap-anywhere max-sm:py-2`}
            >
              {position == null || position === '' ? entry.name : t('seriesEntry', { name: entry.name, position })}
            </Link>
          );
        })}
      </div>
      <p className='tabular text-sm wrap-anywhere text-muted-foreground'>{facts.join(' · ')}</p>
      {edition.is_manual ? <p className='text-sm text-muted-foreground'>{t('byHand')}</p> : null}
      {edition.bnf_retrieved_on ? <p className='text-sm text-muted-foreground'>{t('bnf', { date: day(edition.bnf_retrieved_on) })}</p> : null}
    </div>
  );
}
