import { CLUB_TIME_ZONE } from '@shelf/shared';

/** An instant as the club's clock reads it, in the shape of a `datetime-local` field. */
export function toClubTime(at: string | number): string {
  const read = new Intl.DateTimeFormat('sv-SE', { timeZone: CLUB_TIME_ZONE, dateStyle: 'short', timeStyle: 'short' });
  // The year is padded to four digits, which `Date.parse` needs before 1000.
  return read
    .format(new Date(at))
    .replace(' ', 'T')
    .replace(/^\d+/, (year) => year.padStart(4, '0'));
}

/** The instant the club's clock reads `typed`, as the API takes it. */
export function fromClubTime(typed: string): string {
  const wall = Date.parse(`${typed}Z`);
  const offset = (at: number) => Date.parse(`${toClubTime(at)}Z`) - at;
  // Twice: the offset that applies is the one at the instant, not at the wall time.
  return new Date(wall - offset(wall - offset(wall))).toISOString();
}
