import type { TranslationsOf } from '@shelf/shared';

/** The titles of Admin mode's pages, and the way into it from Profile (namespace `admin`). */
export const fr = {
  mode: 'Mode administrateur',
  meetings: 'Rencontres',
  newMeeting: 'Nouvelle rencontre',
  meeting: 'Rencontre',
  blog: 'Blog',
  post: 'Article',
  catalogue: 'Catalogue',
  catalogueNav: 'Sections du catalogue',
  tabs: {
    books: 'Livres',
    authors: 'Auteurs',
    series: 'Séries',
    tags: 'Tags',
    suggestions: 'Suggestions',
  },
  book: 'Livre',
  author: 'Auteur',
  oneSeries: 'Série',
  members: 'Membres',
} as const;

export const en = {
  mode: 'Admin mode',
  meetings: 'Meetings',
  newMeeting: 'New Meeting',
  meeting: 'Meeting',
  blog: 'Blog',
  post: 'Blog Post',
  catalogue: 'Catalogue',
  catalogueNav: 'Catalogue sections',
  tabs: {
    books: 'Books',
    authors: 'Authors',
    series: 'Series',
    tags: 'Tags',
    suggestions: 'Suggestions',
  },
  book: 'Book',
  author: 'Author',
  oneSeries: 'Series',
  members: 'Members',
} as const satisfies TranslationsOf<typeof fr>;
