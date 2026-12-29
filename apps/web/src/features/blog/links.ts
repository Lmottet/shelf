// The blog's addresses (ADR 0013). Its pages are outside the app's router: every link is a plain one.

import type { Language } from '@shelf/contract/model';

/** The list, in one language or all, from the newest Post or from a cursor. */
export function blogListHref(language?: Language, cursor?: string) {
  const search = new URLSearchParams();
  if (language) search.set('language', language);
  if (cursor) search.set('cursor', cursor);
  const query = search.toString();
  return query ? `/blog?${query}` : '/blog';
}

export const blogPostHref = (slug: string) => `/blog/${encodeURIComponent(slug)}`;

export const blogFeedHref = '/blog/feed.xml';
