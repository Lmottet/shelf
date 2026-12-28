import { useQuery } from '@tanstack/react-query';

import type { TFunction } from 'i18next';

import { listLibraryItems } from '@shelf/contract';
import type { OwnLibraryItem } from '@shelf/contract/model';
import { CLUB_TIME_ZONE, ownItemsQueryOptions } from '@shelf/shared';

import { unwrap } from '@/lib/api';

/** Every item of your Library, Wishlist included. */
export function useOwnItems() {
  return useQuery(ownItemsQueryOptions((signal) => unwrap(listLibraryItems({ signal }))));
}

/** Today's date as the API counts it, `YYYY-MM-DD`. */
export function today(): string {
  return new Intl.DateTimeFormat('en-CA', { timeZone: CLUB_TIME_ZONE }).format(new Date());
}

/** Where a book being read stands: page, chapter or time left, with the percentage when the Length is known. */
export function position(item: OwnLibraryItem, t: TFunction<'library'>): string | null {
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
      at = t('entry.timeLeft', { time: hours ? `${hours} h ${minutes}` : `${progress.position} min` });
      break;
    }
  }
  return progress.percent == null ? at : `${at} · ${t('entry.percent', { percent: progress.percent })}`;
}
