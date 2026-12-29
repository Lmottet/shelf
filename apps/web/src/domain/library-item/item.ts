import { CLUB_TIME_ZONE } from '@shelf/shared';

/** Today's date as the API counts it, `YYYY-MM-DD`. */
export function today(): string {
  return new Intl.DateTimeFormat('en-CA', { timeZone: CLUB_TIME_ZONE }).format(new Date());
}
