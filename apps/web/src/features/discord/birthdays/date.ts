/** A year with every day, so that 29 February reads as itself. */
const LEAP_YEAR = 2000;

/** How many days a month (1 to 12) has, 29 for February. */
export function daysIn(month: number): number {
  return new Date(Date.UTC(LEAP_YEAR, month, 0)).getUTCDate();
}

/** "10 March", without a year. */
export function dayAndMonth(month: number, day: number, language: string | undefined): string {
  return new Intl.DateTimeFormat(language, { day: 'numeric', month: 'long', timeZone: 'UTC' }).format(Date.UTC(LEAP_YEAR, month - 1, day));
}

export function monthName(month: number, language: string | undefined): string {
  return new Intl.DateTimeFormat(language, { month: 'long', timeZone: 'UTC' }).format(Date.UTC(LEAP_YEAR, month - 1, 1));
}
