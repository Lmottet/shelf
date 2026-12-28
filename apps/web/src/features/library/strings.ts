import type { TranslationsOf } from '@shelf/shared';

/** My library, its tabs and the pages that add a book (namespace `library`). */
export const fr = {
  title: 'Ma bibliothèque',
  nav: 'Sections de la bibliothèque',
  tabs: {
    books: 'Livres',
    wishlist: '$t(domain:wishlist)',
    loans: 'Prêts',
    quotes: 'Citations',
  },
  add: 'Ajouter un livre',
  addManual: 'Ajouter un livre à la main',
} as const;

export const en = {
  title: 'My library',
  nav: 'Library sections',
  tabs: {
    books: 'Books',
    wishlist: '$t(domain:wishlist)',
    loans: 'Loans',
    quotes: 'Quotes',
  },
  add: 'Add a book',
  addManual: 'Add a book by hand',
} as const satisfies TranslationsOf<typeof fr>;
