import type { LibraryStats } from '@shelf/contract/model';

/** Whether there is anything to count: chapters and listening can be there with no book and no page. */
export function hasFigures(stats: Pick<LibraryStats, 'books_finished' | 'pages_read' | 'chapters_read' | 'minutes_listened'>) {
  return stats.books_finished > 0 || stats.pages_read > 0 || stats.chapters_read > 0 || stats.minutes_listened > 0;
}
