import { editionSubjects, type Subject } from '@/libs/invalidation';

// What the answers about a Library show, the same for yours and for another member's.

/** A Library Item: its Reading status and progress, whether it is lent, its Tags and its Edition. */
export const itemSubjects = ['library-item', 'reading', 'progress-entry', 'loan', 'tag', ...editionSubjects] as const satisfies readonly Subject[];

/** Figures for a year: what was read, its pages and Tags, the Loans given and the Reading goal. */
export const statsSubjects = [...itemSubjects, 'reading-goal', 'sitting'] as const satisfies readonly Subject[];

/** Books finished, each with your rating. */
export const finishedSubjects = ['library-item', 'reading', ...editionSubjects] as const satisfies readonly Subject[];

/** The Streak and Badges, worked out from the history on every read. */
export const badgeSubjects = [
  'library-item',
  'edition',
  'reading',
  'progress-entry',
  'quote',
  'loan',
  'reading-goal',
  'sitting',
] as const satisfies readonly Subject[];

/** Readings and progress entries: their percentages are worked out from the Edition's Length. */
export const readingSubjects = ['reading', 'progress-entry', 'edition'] as const satisfies readonly Subject[];

export const quoteSubjects = ['quote'] as const satisfies readonly Subject[];

/** The Sittings of one Reading, which go with it. */
export const sittingSubjects = ['sitting', 'reading'] as const satisfies readonly Subject[];

/** The running timer, with the title of the book it is on and where that book stands. */
export const timerSubjects = [...sittingSubjects, 'progress-entry', 'library-item', 'edition'] as const satisfies readonly Subject[];
