import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';

import type { Edition, OwnLibraryItem, ReadingPosition } from '@shelf/contract/model';

import { splitMinutes } from '@/domain/library-item/length';

/** Where a book being read stands: page, chapter or time left, with the percentage when the Length is known. */
function position(edition: Edition, progress: ReadingPosition, t: TFunction<'libraryItem'>, isPercentSaid = true): string {
  let at: string;
  switch (progress.unit) {
    case 'page':
      at = edition.page_count
        ? t('entry.pageOf', { position: progress.position, length: edition.page_count })
        : t('entry.page', { position: progress.position });
      break;
    case 'chapter':
      at = edition.chapter_count
        ? t('entry.chapterOf', { position: progress.position, length: edition.chapter_count })
        : t('entry.chapter', { position: progress.position });
      break;
    case 'remaining_minutes': {
      const { hours, minutes } = splitMinutes(progress.position);
      const time = hours ? t('entry.hoursMinutes', { hours, minutes: String(minutes).padStart(2, '0') }) : t('entry.minutes', { minutes });
      at = t('entry.timeLeft', { time });
      break;
    }
  }
  return !isPercentSaid || progress.percent == null ? at : `${at} · ${t('entry.percent', { percent: progress.percent })}`;
}

/** Where a book stands, for one being read. */
export function positionOf(edition: Edition, progress: ReadingPosition, t: TFunction<'libraryItem'>): string {
  return position(edition, progress, t, false);
}

export function readingPosition(item: Pick<OwnLibraryItem, 'edition' | 'reading_status' | 'progress'>, t: TFunction<'libraryItem'>): string | null {
  return item.reading_status === 'reading' && item.progress ? position(item.edition, item.progress, t) : null;
}

/** Where you are with a book; nothing for one not started. */
export function useStatusText() {
  const { t } = useTranslation(['libraryItem', 'domain']);
  return (item: OwnLibraryItem): string | null => {
    if (item.reading_status === 'not_started') return null;
    const status = t(`domain:readingStatus.${item.reading_status}`);
    const at = readingPosition(item, t);
    return at ? `${status} · ${at}` : status;
  };
}

/** "35 min", or "1 h 05". */
export function useMinutesLength() {
  const { t } = useTranslation('libraryItem');
  return (whole: number) => {
    const { hours, minutes } = splitMinutes(whole);
    return hours ? t('entry.hoursMinutes', { hours, minutes: String(minutes).padStart(2, '0') }) : t('entry.minutes', { minutes });
  };
}

/** The same from a start to an end, less the Pauses; never less than nothing. */
export function useSittingLength() {
  const length = useMinutesLength();
  return (from: string, to: string | number, pausedSeconds = 0) => {
    const elapsed = new Date(to).getTime() - Date.parse(from) - pausedSeconds * 1000;
    return length(Math.max(0, Math.floor(elapsed / 60_000)));
  };
}
