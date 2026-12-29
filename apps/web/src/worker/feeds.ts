import { listPublicPosts } from '@/domain/blog/public';
import { blogFeedHref, blogListHref } from '@/features/blog/links';

import { patience } from './policy';
import { changedAt, feedEntry, sitemapEntry, xml } from './post-description';

/** The Free plan allows 50 requests to other hosts per request: 800 Posts fit under this. */
const mostPages = 40;

/** The newest Posts of both languages, with excerpts only. */
export async function atomFeed(origin: string): Promise<string> {
  const { posts } = await listPublicPosts({}, AbortSignal.timeout(patience));
  const feed = origin + blogFeedHref;
  const updated =
    posts
      .map((post) => changedAt(post))
      .toSorted((a, b) => Date.parse(a) - Date.parse(b))
      .at(-1) ?? new Date(0).toISOString();
  const entries = posts.map((post) => feedEntry(post, origin));
  return `<?xml version="1.0" encoding="utf-8"?><feed xmlns="http://www.w3.org/2005/Atom"><title>Hexbound</title><id>${xml(feed)}</id><link rel="self" href="${xml(feed)}"/><link href="${xml(origin + blogListHref())}"/><updated>${updated}</updated>${entries.join('')}</feed>`;
}

/** The list and every published Post. */
export async function sitemap(origin: string): Promise<string> {
  const signal = AbortSignal.timeout(patience);
  const urls = [`<url><loc>${xml(origin + blogListHref())}</loc></url>`];
  let cursor: string | undefined;
  for (let page = 0; page < mostPages; page++) {
    const { posts, next_cursor } = await listPublicPosts({ cursor }, signal);
    for (const post of posts) urls.push(sitemapEntry(post, origin));
    if (!next_cursor) break;
    cursor = next_cursor;
    if (page === mostPages - 1) console.error('the sitemap leaves out the oldest Posts', { pages: mostPages });
  }
  return `<?xml version="1.0" encoding="utf-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${urls.join('')}</urlset>`;
}
