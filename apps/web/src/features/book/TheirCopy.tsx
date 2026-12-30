import { useState, type ReactNode } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { LibraryItemView, Reading } from '@shelf/contract/model';
import { readingStatusLabelKey } from '@shelf/shared';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useMemberLoans, useMemberProgress, useMemberQuotes, useMemberReadings, useMemberSittings } from '@/domain/library-item/member';
import { Rating } from '@/features/library-item/Rating';

import { Section, textLink, touch } from './Parts';
import { QuoteText } from './Quotes';
import { useSittingLine } from './Sittings';
import { TagList, TagPill } from './Tags';
import { useWording } from './wording';

/** Blurred until pressed, for this visit only. */
function Spoiler({ children }: Readonly<{ children: ReactNode }>) {
  const { t } = useTranslation('book');
  const [isShown, setIsShown] = useState(false);
  if (isShown) return <>{children}</>;
  return (
    <div className='flex flex-col items-start gap-1'>
      <div aria-hidden inert className='blur-sm select-none'>
        {children}
      </div>
      <Button
        variant='outline'
        size='sm'
        className={touch}
        onClick={() => {
          setIsShown(true);
        }}
      >
        {t('showSpoiler')}
      </Button>
    </div>
  );
}

interface Whose {
  libraryId: string;
  itemId: string;
}

function Failed({ query }: Readonly<{ query: { isError: boolean; error: Error | null; refetch: () => unknown } }>) {
  return query.isError && query.error ? <LoadFailure error={query.error} onRetry={() => void query.refetch()} /> : null;
}

function TheirProgress({ libraryId, itemId, readingId }: Readonly<Whose & { readingId: string }>) {
  const { t } = useTranslation('book');
  const { day, position } = useWording();
  const entries = useMemberProgress(libraryId, itemId, readingId);
  if (!entries.data) return entries.isError ? <Failed query={entries} /> : <Loading />;
  if (entries.data.length === 0) return <p className='text-sm text-muted-foreground'>{t('noProgress')}</p>;
  return (
    <ul className='tabular rounded-lg bg-secondary px-4 py-2 text-sm'>
      {entries.data.map((entry) => (
        <li key={entry.id}>{`${day(entry.on)} · ${position(entry)}`}</li>
      ))}
    </ul>
  );
}

/** Hidden when there is none. */
function TheirSittings({ libraryId, itemId, readingId }: Readonly<Whose & { readingId: string }>) {
  const line = useSittingLine();
  const sittings = useMemberSittings(libraryId, itemId, readingId);
  if (!sittings.data) return <Failed query={sittings} />;
  return sittings.data.length === 0 ? null : (
    <ul className='tabular rounded-lg bg-secondary px-4 py-2 text-sm'>
      {sittings.data.map((sitting) => (
        <li key={sitting.id}>{line(sitting)}</li>
      ))}
    </ul>
  );
}

function TheirReading({ reading, ...whose }: Readonly<Whose & { reading: Reading }>) {
  const { t } = useTranslation('book');
  const { span, outcome } = useWording();
  const [isShown, setIsShown] = useState(false);
  const dates = span(reading.started_on, reading.finished_on, !reading.outcome && !reading.finished_on);
  return (
    <li className='flex flex-col gap-2 py-2'>
      <div className='flex flex-wrap items-center justify-between gap-2'>
        <p className='text-sm'>
          {outcome(reading)}
          <span className='tabular block text-muted-foreground'>{dates}</span>
        </p>
        <button
          type='button'
          className={`${textLink} cursor-pointer text-sm max-sm:py-3`}
          aria-expanded={isShown}
          aria-label={t('progressOf', { reading: `${outcome(reading)}, ${dates}` })}
          onClick={() => {
            setIsShown(!isShown);
          }}
        >
          {t('progress')}
        </button>
      </div>
      {isShown ? (
        <>
          <TheirProgress {...whose} readingId={reading.id} />
          <TheirSittings {...whose} readingId={reading.id} />
        </>
      ) : null}
    </li>
  );
}

/** Empty sections are hidden. */
function TheirRecords(whose: Readonly<Whose>) {
  const { t } = useTranslation('book');
  const { span } = useWording();
  const quotes = useMemberQuotes(whose.libraryId, whose.itemId);
  const readings = useMemberReadings(whose.libraryId, whose.itemId);
  const loans = useMemberLoans(whose.libraryId, whose.itemId);
  return (
    <>
      <Failed query={quotes} />
      {quotes.data?.length ? (
        <Section title={t('quotes')}>
          <ul className='flex flex-col divide-y'>
            {quotes.data.map((quote) => (
              <li key={quote.id} className='py-3'>
                {quote.spoiler ? (
                  <Spoiler>
                    <QuoteText quote={quote} />
                  </Spoiler>
                ) : (
                  <QuoteText quote={quote} />
                )}
              </li>
            ))}
          </ul>
        </Section>
      ) : null}
      <Failed query={readings} />
      {readings.data?.length ? (
        <Section title={t('readings')}>
          <ul className='flex flex-col divide-y'>
            {readings.data.map((reading) => (
              <TheirReading key={reading.id} {...whose} reading={reading} />
            ))}
          </ul>
        </Section>
      ) : null}
      <Failed query={loans} />
      {loans.data?.length ? (
        <Section title={t('loans')}>
          <ul className='flex flex-col divide-y'>
            {loans.data.map((loan) => (
              <li key={loan.id} className='py-2 text-sm wrap-anywhere'>
                {t(loan.direction === 'lent' ? 'lentTo' : 'borrowedFrom', { name: loan.user?.display_name ?? loan.name ?? t('aMember') })}
                <span className='tabular block text-muted-foreground'>{span(loan.started_on, loan.returned_on, !loan.returned_on)}</span>
              </li>
            ))}
          </ul>
        </Section>
      ) : null}
    </>
  );
}

/** Someone else's copy, read-only, in the place of yours. */
export function TheirCopy({
  editionId,
  libraryId,
  name,
  item,
}: Readonly<{ editionId: string; libraryId: string; name: string | null | undefined; item: LibraryItemView }>) {
  const { t } = useTranslation(['book', 'libraryItem', 'domain']);
  const { position } = useWording();
  const owned = { owned: null, borrowed: t('hasBorrowed'), wishlist: t('wants') }[item.ownership];
  const status = item.reading_status === 'not_started' ? null : t(readingStatusLabelKey(item.reading_status));
  const group = (label: string, isMoods: boolean) => {
    const tags = item.tags.filter((tag) => tag.is_mood === isMoods);
    return tags.length > 0 ? (
      <TagList label={label} isNamed={isMoods}>
        {tags.map((tag) => (
          <li key={tag.id}>
            {tag.is_spoiler ? (
              <Spoiler>
                <TagPill tag={tag} />
              </Spoiler>
            ) : (
              <TagPill tag={tag} />
            )}
          </li>
        ))}
      </TagList>
    ) : null;
  };

  return (
    <Section
      level={2}
      title={t('theirCopy', { name: name ?? t('aMember') })}
      action={
        <Link to='/books/$editionId' params={{ editionId }} search={{}} className={`${textLink} text-sm max-sm:py-2.5`}>
          {t('backToYours')}
        </Link>
      }
    >
      <div className='flex flex-col gap-6'>
        <div className='flex flex-wrap items-center gap-2'>
          {status ? <Badge variant={item.reading_status === 'reading' ? 'primary' : 'neutral'}>{status}</Badge> : null}
          {owned ? <Badge>{owned}</Badge> : null}
          {item.lent ? <Badge>{t('isLent')}</Badge> : null}
          {item.rating ? <Rating rating={item.rating} isTheirs /> : null}
          {item.reading_status === 'reading' && item.progress ? <span className='tabular text-sm'>{position(item.progress)}</span> : null}
        </div>
        {item.tags.length > 0 ? (
          <Section title={t('tags')}>
            {group(t('tags'), false)}
            {group(t('moods'), true)}
          </Section>
        ) : null}
        {item.notes ? (
          <Section title={t('notes')}>
            <p className='wrap-anywhere whitespace-pre-line'>{item.notes}</p>
          </Section>
        ) : null}
        <TheirRecords libraryId={libraryId} itemId={item.id} />
      </div>
    </Section>
  );
}
