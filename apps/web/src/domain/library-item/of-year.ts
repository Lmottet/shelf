/** The `?year=` a stats call takes; none for all time. */
export const ofYear = (year: number | null) => (year === null ? undefined : { year });
