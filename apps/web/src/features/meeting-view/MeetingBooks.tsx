import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { MeetingSummary } from '@shelf/contract/model';

import { cn } from '@/utils/cn';

const bookLink = 'rounded-sm font-serif font-semibold wrap-anywhere text-primary focus-ring hover:underline max-sm:py-2';

/** The books and Series a Meeting discusses, by title or name. */
export function MeetingBooks({
  references,
  stacked,
  large,
}: Readonly<{
  references: MeetingSummary['references'];
  /** One a line, where titles side by side would read as one. */
  stacked?: boolean;
  /** The size of a book's title, where the books are what the block shows. */
  large?: boolean;
}>) {
  const { t } = useTranslation('meetingView');
  if (references.length === 0) return null;
  return (
    <ul
      aria-label={t('books')}
      className={cn('flex gap-y-1', large ? 'text-base sm:text-lg' : 'text-sm', stacked ? 'flex-col items-start' : 'flex-wrap gap-x-3')}
    >
      {references.map((reference) =>
        reference.kind === 'edition' ? (
          <li key={reference.edition.id}>
            <Link to='/books/$editionId' params={{ editionId: reference.edition.id }} className={bookLink}>
              {reference.edition.title}
            </Link>
          </li>
        ) : (
          <li key={reference.series.id}>
            <Link to='/series/$seriesId' params={{ seriesId: reference.series.id }} className={bookLink}>
              {reference.series.name}
            </Link>
          </li>
        ),
      )}
    </ul>
  );
}
