/** How many days a month (1 to 12) has, 29 for February. */
export function daysIn(month: number): number {
  // Any leap year.
  return new Date(Date.UTC(2000, month, 0)).getUTCDate();
}
