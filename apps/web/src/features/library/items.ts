import { useQuery, useQueryClient } from '@tanstack/react-query';

import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';

import { listLibraryItems } from '@shelf/contract';
import type { Format, LengthChange, OwnLibraryItem } from '@shelf/contract/model';
import { CLUB_TIME_ZONE, libraryKeys, ownItemsQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';

/** Every item of your Library, Wishlist included. */
export function useOwnItems() {
  return useQuery(ownItemsQueryOptions((signal) => unwrap(listLibraryItems({ signal }))));
}

/**
 * Shows a saved change to one item at once (`null`: it is gone), then reads the Library again, so
 * that a read that fails leaves what was saved on screen.
 */
export function useItemSaved(id: string) {
  const queryClient = useQueryClient();
  return async (change: (item: OwnLibraryItem) => OwnLibraryItem | null) => {
    await queryClient.cancelQueries({ queryKey: libraryKeys.ownItems() });
    queryClient.setQueryData(libraryKeys.ownItems(), (held) => held?.flatMap((item) => (item.id === id ? (change(item) ?? []) : item)));
    void queryClient.invalidateQueries({ queryKey: libraryKeys.all });
  };
}

/** The id of a book's title in its list, where focus goes when the button pressed is gone. */
export const bookTitleId = (itemId: string) => `book-${itemId}`;

export function focusBook(itemId: string) {
  document.querySelector<HTMLElement>(`#${bookTitleId(itemId)}`)?.focus();
}

/** Where each Format keeps an Edition's Length. */
export const lengthFields = {
  physical: 'page_count',
  ebook: 'chapter_count',
  audio: 'duration_minutes',
} as const satisfies Record<Format, keyof LengthChange>;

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
      const time = hours ? t('entry.hoursMinutes', { hours, minutes }) : t('entry.minutes', { minutes: progress.position });
      at = t('entry.timeLeft', { time });
      break;
    }
  }
  return progress.percent == null ? at : `${at} · ${t('entry.percent', { percent: progress.percent })}`;
}

/** Where a book stands, for one being read. */
export function readingPosition(item: OwnLibraryItem, t: TFunction<'library'>): string | null {
  return item.reading_status === 'reading' ? position(item, t) : null;
}

/** Where you are with a book; nothing for one not started. */
export function useStatusText() {
  const { t } = useTranslation(['library', 'domain']);
  return (item: OwnLibraryItem): string | null => {
    if (item.reading_status === 'not_started') return null;
    const status = t(`domain:readingStatus.${item.reading_status}`);
    const at = readingPosition(item, t);
    return at ? `${status} · ${at}` : status;
  };
}
