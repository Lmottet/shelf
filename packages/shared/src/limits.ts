/**
 * The API's limits that the apps hold typed input to (apps/api/src/limits.rs); rule-examples.json
 * holds both to them. Lengths are in characters (code points), unless the name says bytes.
 */
export const LIMITS = {
  title: 500,
  name: 500,
  coverUrlBytes: 2048,
  seriesPosition: 50,
  editionAuthors: 50,
  pages: 100_000,
  chapters: 10_000,
  minutes: 100_000,
  notes: 20_000,
  quote: 1000,
  borrowerName: 100,
  tagName: 50,
  tagNote: 1000,
  postTitle: 200,
  postExcerpt: 300,
  postBody: 100_000,
  postSlug: 80,
  postReferences: 30,
  imageAlt: 300,
  imageBytes: 5_242_880,
  meetingPlace: 200,
  bookClubName: 60,
  meetingLink: 2000,
  meetingDescription: 2000,
  meetingReferences: 10,
  keywords: 20,
  keywordMin: 2,
  keywordMax: 100,
  quoteLocation: 100_000,
  message: 2000,
  discordName: 50,
  goalBooks: 10_000,
  goalPages: 10_000_000,
} as const;

/** Whether text is at most `max` characters, as the API counts them: `.length` counts an emoji twice. */
export const isWithin = (text: string, max: number) => Array.from(text).length <= max;
