import { useState, type ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import type { LibraryItemView } from '@shelf/contract/model';
import { readingStatusLabelKey } from '@shelf/shared';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useMemberLoans, useMemberQuotes } from '@/domain/library-item/member';
import { partyName } from '@/domain/loan/party';
import { Rating } from '@/features/library-item/Rating';

import { Section } from './Parts';
import { QuoteText } from './Quotes';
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

/** Empty sections are hidden. */
function TheirRecords(whose: Readonly<Whose>) {
  const { t } = useTranslation('book');
  const { span } = useWording();
  const quotes = useMemberQuotes(whose.libraryId, whose.itemId);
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
      <Failed query={loans} />
      {loans.data?.length ? (
        <Section title={t('loans')}>
          <ul className='flex flex-col divide-y'>
            {loans.data.map((loan) => (
              <li key={loan.id} className='py-2 text-sm wrap-anywhere'>
                {t(loan.way === 'lent' ? 'lentTo' : 'borrowedFrom', { name: partyName(loan.other) || t('aMember') })}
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
export function TheirCopy({ libraryId, name, item }: Readonly<{ libraryId: string; name: string | null | undefined; item: LibraryItemView }>) {
  const { t } = useTranslation(['book', 'libraryItem', 'domain']);
  const { position } = useWording();
  const progress = item.reading_status === 'reading' ? item.progress : null;
  // Says what they have of it: a copy, a loan, or only the wish.
  const title = { owned: 'theirCopy', borrowed: 'theyBorrowed', wishlist: 'theirWish' } as const;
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
    <Section level={2} title={t(title[item.ownership], { name: name ?? t('aMember') })}>
      <div className='flex flex-col gap-6'>
        <div className='flex flex-col gap-3'>
          <div className='flex flex-wrap items-center gap-2'>
            {status ? <Badge variant={item.reading_status === 'reading' ? 'primary' : 'neutral'}>{status}</Badge> : null}
            {item.lent ? <Badge>{t('isLent')}</Badge> : null}
            {item.rating ? <Rating rating={item.rating} isTheirs /> : null}
          </div>
          {progress?.percent == null ? (
            progress && <p className='tabular text-sm'>{position(progress)}</p>
          ) : (
            <div className='flex max-w-xs items-center gap-2'>
              <span aria-hidden className='h-1.5 flex-1 overflow-hidden rounded-full bg-primary-soft'>
                <span className='block h-full rounded-full bg-primary' style={{ width: `${progress.percent}%` }} />
              </span>
              <span className='tabular text-sm'>{t('libraryItem:entry.percent', { percent: progress.percent })}</span>
            </div>
          )}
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
