import type { Format, LengthChange, OwnLibraryItem } from '@shelf/contract/model';
import { CLUB_TIME_ZONE } from '@shelf/shared';

/** Where each Format keeps an Edition's Length. */
export const lengthFields = {
  physical: 'page_count',
  ebook: 'chapter_count',
  audio: 'duration_minutes',
} as const satisfies Record<Format, keyof LengthChange>;

export function isLengthUnknown({ edition }: OwnLibraryItem): boolean {
  return edition[lengthFields[edition.format]] == null;
}

/** Today's date as the API counts it, `YYYY-MM-DD`. */
export function today(): string {
  return new Intl.DateTimeFormat('en-CA', { timeZone: CLUB_TIME_ZONE }).format(new Date());
}
