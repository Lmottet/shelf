import { CLUB_TIME_ZONE, type Language } from '@shelf/shared';

// How dates and lists read in the language shown.

/** A year with every day, so that 29 February reads as itself. */
const LEAP_YEAR = 2000;

const date = (at: number | Date, language: Language, options: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(language, options).format(at);

/** "10 Mar 2026", for a day written `YYYY-MM-DD`. */
export function formatDay(day: string, language: Language) {
  return date(new Date(day), language, { dateStyle: 'medium', timeZone: 'UTC' });
}

/** "10 March 2026": the day of an instant, in the club's time. */
export function formatInstantDay(at: string, language: Language) {
  return date(new Date(at), language, { day: 'numeric', month: 'long', year: 'numeric', timeZone: CLUB_TIME_ZONE });
}

/** "10 March", without a year. */
export function formatDayAndMonth(month: number, day: number, language: Language) {
  return date(Date.UTC(LEAP_YEAR, month - 1, day), language, { day: 'numeric', month: 'long', timeZone: 'UTC' });
}

export function formatMonth(month: number, language: Language) {
  return date(Date.UTC(LEAP_YEAR, month - 1, 1), language, { month: 'long', timeZone: 'UTC' });
}

/** "Tuesday 14:00" in the club's time, for an instant hours away. */
export function formatWeekdayAndTime(at: string, language: Language) {
  return date(new Date(at), language, { weekday: 'long', hour: 'numeric', minute: '2-digit', timeZone: CLUB_TIME_ZONE });
}

/** The same with its date, for an instant days away. */
export function formatDateAndTime(at: string, language: Language) {
  return date(new Date(at), language, {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    hour: 'numeric',
    minute: '2-digit',
    timeZone: CLUB_TIME_ZONE,
  });
}

/** "Tue 14 Jan, 14:00", for a line with no room to spare. */
export function formatShortDateAndTime(at: string, language: Language) {
  return date(new Date(at), language, {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    hour: 'numeric',
    minute: '2-digit',
    timeZone: CLUB_TIME_ZONE,
  });
}

/** "14:00" in the club's time. */
export function formatShortTime(at: string, language: Language) {
  return time(at, language);
}

/** "a, b and c". */
export function formatList(items: readonly string[], language: Language) {
  return new Intl.ListFormat(language).format(items);
}

/** A 3-letter code as a name in the language shown, or the code where the browser has none. */
export function languageName(code: string, language: Language): string {
  try {
    return new Intl.DisplayNames([language], { type: 'language' }).of(code) ?? code;
  } catch {
    return code;
  }
}

/** The first letter of a date that starts a heading or a line: French writes its days in lowercase. */
const sentence = (text: string, language: Language) => text.charAt(0).toLocaleUpperCase(language) + text.slice(1);

const clubYear = (at: number) => date(at, 'en', { year: 'numeric', timeZone: CLUB_TIME_ZONE });

/** "Tuesday 14 January" in the club's time, with the year when it is not this one. */
export function formatMeetingDay(at: string, language: Language, now: number) {
  const instant = Date.parse(at);
  return sentence(
    date(instant, language, {
      weekday: 'long',
      day: 'numeric',
      month: 'long',
      year: clubYear(instant) === clubYear(now) ? undefined : 'numeric',
      timeZone: CLUB_TIME_ZONE,
    }),
    language,
  );
}

const time = (at: string, language: Language) => date(new Date(at), language, { hour: 'numeric', minute: '2-digit', timeZone: CLUB_TIME_ZONE });

/** "18:00", or "18:00 – 20:00"; an end on another day says which. */
export function formatMeetingTimes(startsAt: string, endsAt: string | null | undefined, language: Language, now: number) {
  const start = time(startsAt, language);
  if (!endsAt) return start;
  const isSameDay = formatMeetingDay(startsAt, language, now) === formatMeetingDay(endsAt, language, now);
  const end = isSameDay ? time(endsAt, language) : `${formatMeetingDay(endsAt, language, now)}, ${time(endsAt, language)}`;
  return `${start} – ${end}`;
}
