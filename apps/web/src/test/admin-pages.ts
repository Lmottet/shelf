/** The Meeting’s is the day of `aMeeting()` (`./meetings`), which its page must be served. */
const id = '01936f7e-0000-7000-8000-0000000000d1';

/** Every Admin address with a page of its own, but Discord's, with its title in each language. */
export const adminPages = [
  { path: '/admin/meetings', fr: 'Rencontres', en: 'Meetings' },
  { path: '/admin/meetings/new', fr: 'Nouvelle rencontre', en: 'New meeting' },
  { path: `/admin/meetings/${id}`, fr: 'Mardi 14 janvier 2020', en: 'Tuesday, January 14, 2020' },
  { path: '/admin/blog', fr: 'Blog', en: 'Blog' },
  // Its title is the one of `aPost()` (`./blog`), which its page must be served.
  { path: `/admin/blog/${id}`, fr: 'Winter reads', en: 'Winter reads' },
  { path: '/admin/catalogue/books', fr: 'Catalogue', en: 'Catalogue' },
  { path: `/admin/catalogue/books/${id}`, fr: 'Livre', en: 'Book' },
  { path: '/admin/catalogue/authors', fr: 'Catalogue', en: 'Catalogue' },
  { path: `/admin/catalogue/authors/${id}`, fr: 'Auteur', en: 'Author' },
  { path: '/admin/catalogue/series', fr: 'Catalogue', en: 'Catalogue' },
  { path: `/admin/catalogue/series/${id}`, fr: 'Série', en: 'Series' },
  { path: '/admin/catalogue/tags', fr: 'Catalogue', en: 'Catalogue' },
  { path: '/admin/catalogue/suggestions', fr: 'Catalogue', en: 'Catalogue' },
  { path: '/admin/members', fr: 'Membres', en: 'Members' },
] as const;
