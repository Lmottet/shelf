import type { BlogPostSummary } from '@shelf/contract/model';

import { listPublicPosts } from '@/domain/blog/public';
import { blogFeedHref, blogListHref, blogPostHref } from '@/features/blog/links';

import { patience } from './policy';

/** The Free plan allows 50 requests to other hosts per request: 800 Posts fit under this. */
const mostPages = 40;

const escapes: Record<string, string> = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&apos;' };

/** Text made safe for XML, the control characters it forbids left out. */
function xml(text: string): string {
  // eslint-disable-next-line no-control-regex -- the characters to remove.
  return text.replaceAll(/[\u{0}-\u{8}\u{B}\u{C}\u{E}-\u{1F}]/gu, '').replaceAll(/[&<>"']/g, (character) => escapes[character] ?? character);
}

const changedAt = (post: BlogPostSummary) => post.updated_at ?? post.published_at;

/** The newest Posts of both languages, with excerpts only. */
export async function atomFeed(origin: string): Promise<string> {
  const { posts } = await listPublicPosts({}, AbortSignal.timeout(patience));
  const feed = origin + blogFeedHref;
  const updated =
    posts
      .map((post) => changedAt(post))
      .toSorted((a, b) => Date.parse(a) - Date.parse(b))
      .at(-1) ?? new Date(0).toISOString();
  const entries = posts.map((post) => {
    const address = xml(origin + blogPostHref(post.slug));
    return `<entry xml:lang="${post.language}"><title>${xml(post.title)}</title><link href="${address}"/><id>${address}</id><published>${post.published_at}</published><updated>${changedAt(post)}</updated><author><name>${xml(post.author_name)}</name></author><summary>${xml(post.excerpt)}</summary></entry>`;
  });
  return `<?xml version="1.0" encoding="utf-8"?><feed xmlns="http://www.w3.org/2005/Atom"><title>Hexbound</title><id>${xml(feed)}</id><link rel="self" href="${xml(feed)}"/><link href="${xml(origin + blogListHref())}"/><updated>${updated}</updated>${entries.join('')}</feed>`;
}

/** The list and every published Post. */
export async function sitemap(origin: string): Promise<string> {
  const signal = AbortSignal.timeout(patience);
  const urls = [`<url><loc>${xml(origin + blogListHref())}</loc></url>`];
  let cursor: string | undefined;
  for (let page = 0; page < mostPages; page++) {
    const { posts, next_cursor } = await listPublicPosts({ cursor }, signal);
    for (const post of posts) urls.push(`<url><loc>${xml(origin + blogPostHref(post.slug))}</loc><lastmod>${changedAt(post)}</lastmod></url>`);
    if (!next_cursor) break;
    cursor = next_cursor;
    if (page === mostPages - 1) console.error('the sitemap leaves out the oldest Posts', { pages: mostPages });
  }
  return `<?xml version="1.0" encoding="utf-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${urls.join('')}</urlset>`;
}
