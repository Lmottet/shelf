import { useTranslation } from 'react-i18next';

import type { LibraryStats } from '@shelf/contract/model';

import { SpoilerName } from '@/components/base/SpoilerName';
import type { Spoilers } from '@/components/base/spoilers';
import { Badge } from '@/components/ui/badge';
import { useLanguage } from '@/libs/i18n';

/** Formats, Tags, average rating and Loans given, each only when it says something. */
/** `spoilers` is given for a member's stats, whose way of reading it then is. */
export function HowYouRead({ stats, spoilers }: Readonly<{ stats: LibraryStats; spoilers?: Spoilers }>) {
  const { t } = useTranslation(['stats', 'domain']);
  const language = useLanguage();
  const read = stats.formats.filter((entry) => entry.books_finished > 0);
  const formats = read.length > 1 ? read : [];
  const { top_tags: tags, average_rating: rating, loans_given: loans } = stats;
  if (loans === 0 && rating == null && formats.length === 0 && tags.length === 0) return null;

  return (
    <section className='flex flex-col gap-3 rounded-2xl border bg-card p-5 shadow-sm'>
      <h2 className='font-serif text-2xl font-semibold tracking-tight'>{t(spoilers ? 'how.theirTitle' : 'how.title')}</h2>
      {formats.length > 0 ? (
        <ul aria-label={t('how.formats')} className='tabular flex flex-wrap gap-x-4 text-sm'>
          {formats.map((entry) => (
            <li key={entry.format}>
              {t(`domain:format.${entry.format}`)} <span className='font-semibold'>{entry.books_finished}</span>
            </li>
          ))}
        </ul>
      ) : null}
      {tags.length > 0 ? (
        <ul aria-label={t('how.tags')} className='flex flex-wrap gap-1.5'>
          {tags.map(({ tag, books }) => (
            <li key={tag.id} className='min-w-0'>
              <Badge className='tabular gap-1.5 text-left whitespace-normal'>
                <SpoilerName tag={tag} spoilers={spoilers} /> <span className='font-semibold'>{books}</span>
              </Badge>
            </li>
          ))}
        </ul>
      ) : null}
      {rating == null ? null : (
        <p className='tabular text-sm'>{t('how.rating', { rating: new Intl.NumberFormat(language, { maximumFractionDigits: 1 }).format(rating) })}</p>
      )}
      {loans > 0 ? <p className='tabular text-sm'>{t('how.loans', { count: loans })}</p> : null}
    </section>
  );
}
