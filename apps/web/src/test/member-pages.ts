import { http } from 'msw';

import { getGetOwnDiscordLinkUrl } from '@shelf/contract';

import { apiUrl, aProblem, problemResponse } from './api';

/** Every member address but `/profile`, which has a page of its own, with its title in each language. */
export const memberPages = [
  { path: '/', fr: 'En cours', en: 'Reading' },
  { path: '/library', fr: 'Ma bibliothèque', en: 'My library' },
  { path: '/library/wishlist', fr: 'Ma bibliothèque', en: 'My library' },
  { path: '/library/loans', fr: 'Ma bibliothèque', en: 'My library' },
  { path: '/library/quotes', fr: 'Ma bibliothèque', en: 'My library' },
  { path: '/library/add', fr: 'Ajouter un livre', en: 'Add a book' },
  { path: '/library/add/manual', fr: 'Ajouter un livre à la main', en: 'Add a book by hand' },
  { path: '/books/01936f7e-0000-7000-8000-0000000000b1', fr: 'Livre', en: 'Book' },
  { path: '/authors/01936f7e-0000-7000-8000-0000000000a1', fr: 'Auteur', en: 'Author' },
  { path: '/series/01936f7e-0000-7000-8000-0000000000e1', fr: 'Série', en: 'Series' },
  { path: '/group', fr: 'Le groupe', en: 'The group' },
  { path: '/libraries/01936f7e-0000-7000-8000-000000000002', fr: 'Bibliothèque', en: 'Library' },
  { path: '/libraries/01936f7e-0000-7000-8000-000000000002/wishlist', fr: 'Liste d’envies', en: 'Wishlist' },
  { path: '/libraries/01936f7e-0000-7000-8000-000000000002/stats', fr: 'Statistiques', en: 'Stats' },
  { path: '/meetings', fr: 'Club de lecture', en: 'Book club' },
  { path: '/meetings/01936f7e-0000-7000-8000-0000000000c1', fr: 'Rencontre', en: 'Meeting' },
  { path: '/stats', fr: 'Statistiques', en: 'Stats' },
] as const;

/** `GET /me/discord-link` for a User with no link, which `/profile` asks for. */
export const noDiscordLink = () => http.get(apiUrl(getGetOwnDiscordLinkUrl()), () => problemResponse(aProblem(404, 'not_found')));
