import { useTranslation } from 'react-i18next';

import type { Edition, Progress, ProgressEntry, Reading } from '@shelf/contract/model';

import { splitMinutes } from '@/domain/library-item/length';
import { useLanguage } from '@/libs/i18n';
import { formatDay } from '@/utils/format';

/** Dates of Readings and Loans, as this page says them. */
export function useWording() {
  const { t } = useTranslation(['book', 'libraryItem', 'domain']);
  const language = useLanguage();
  const day = (value: string | null | undefined) => (value ? formatDay(value, language) : null);

  const time = (total: number) => {
    const { hours, minutes } = splitMinutes(total);
    return hours
      ? t('libraryItem:entry.hoursMinutes', { hours, minutes: String(minutes).padStart(2, '0') })
      : t('libraryItem:entry.minutes', { minutes });
  };

  return {
    day,
    time,
    /** "3 Mar 2026 → 10 Mar 2026", saying which end is not known. */
    span: (from: string | null | undefined, to: string | null | undefined, isOpenEnded: boolean) => {
      const end = isOpenEnded ? t('now') : (day(to) ?? t('unknownDate'));
      return `${day(from) ?? t('unknownDate')} → ${end}`;
    },
    outcome: (reading: Pick<Reading, 'outcome' | 'finished_on'>) => {
      if (reading.outcome === 'abandoned') return t('domain:readingStatus.abandoned');
      return reading.outcome || reading.finished_on ? t('domain:readingStatus.finished') : t('domain:readingStatus.reading');
    },
    position: ({ unit, position, percent }: Progress | ProgressEntry) => {
      let at: string;
      if (unit === 'page') at = t('libraryItem:entry.page', { position });
      else if (unit === 'chapter') at = t('libraryItem:entry.chapter', { position });
      else at = t('libraryItem:entry.timeLeft', { time: time(position) });
      return percent == null ? at : `${at} · ${t('libraryItem:entry.percent', { percent })}`;
    },
    length: (edition: Edition) => {
      if (edition.format === 'physical') return edition.page_count == null ? null : t('pages', { count: edition.page_count });
      if (edition.format === 'ebook') return edition.chapter_count == null ? null : t('chapters', { count: edition.chapter_count });
      return edition.duration_minutes == null ? null : time(edition.duration_minutes);
    },
  };
}
