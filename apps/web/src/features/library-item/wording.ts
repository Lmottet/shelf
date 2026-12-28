import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';

/** Where a book being read stands: page, chapter or time left, with the percentage when the Length is known. */
export function position(item: OwnLibraryItem, t: TFunction<'libraryItem'>): string | null {
  const { progress, edition } = item;
  if (!progress) return null;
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
      const hours = Math.floor(progress.position / 60);
      const minutes = String(progress.position % 60).padStart(2, '0');
      const time = hours ? t('entry.hoursMinutes', { hours, minutes }) : t('entry.minutes', { minutes: progress.position });
      at = t('entry.timeLeft', { time });
      break;
    }
  }
  return progress.percent == null ? at : `${at} · ${t('entry.percent', { percent: progress.percent })}`;
}

/** Where a book stands, for one being read. */
export function readingPosition(item: OwnLibraryItem, t: TFunction<'libraryItem'>): string | null {
  return item.reading_status === 'reading' ? position(item, t) : null;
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
