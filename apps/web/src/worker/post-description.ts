// What a Post says to machines: search engines, link previews, the feed and the sitemap.

import type { BlogPostSummary, PublicBlogPost } from '@shelf/contract/model';

import { blogListHref, blogPostHref } from '@/features/blog/links';

import type { PageHead } from './Document';

export const postAddress = (post: BlogPostSummary, origin: string) => origin + blogPostHref(post.slug);

/** When what a reader sees last changed. */
export const changedAt = (post: BlogPostSummary) => post.updated_at ?? post.published_at;

const escapes: Record<string, string> = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&apos;' };

/** Text made safe for XML, the control characters it forbids left out. */
export function xml(text: string): string {
  // eslint-disable-next-line no-control-regex -- the characters to remove.
  return text.replaceAll(/[\u{0}-\u{8}\u{B}\u{C}\u{E}-\u{1F}]/gu, '').replaceAll(/[&<>"']/g, (character) => escapes[character] ?? character);
}

/** Its entry in the Atom feed, with the excerpt only. */
export function feedEntry(post: BlogPostSummary, origin: string) {
  const address = xml(postAddress(post, origin));
  return `<entry xml:lang="${post.language}"><title>${xml(post.title)}</title><link href="${address}"/><id>${address}</id><published>${post.published_at}</published><updated>${changedAt(post)}</updated><author><name>${xml(post.author_name)}</name></author><summary>${xml(post.excerpt)}</summary></entry>`;
}

export const sitemapEntry = (post: BlogPostSummary, origin: string) =>
  `<url><loc>${xml(postAddress(post, origin))}</loc><lastmod>${changedAt(post)}</lastmod></url>`;

/** The one book a rated Post judges: a verdict over several would be nobody's. */
function judged(post: PublicBlogPost) {
  const books = post.references.flatMap((reference) => (reference.kind === 'edition' ? [reference.edition] : []));
  return post.rating && books.length === 1 ? books[0] : undefined;
}

/** schema.org's account of a Post. */
function linkedData(post: PublicBlogPost, url: string, publisher: string) {
  const author = { '@type': 'Person', name: post.author_name };
  const posting = {
    '@type': 'BlogPosting',
    headline: post.title,
    description: post.excerpt,
    url,
    mainEntityOfPage: url,
    inLanguage: post.language,
    datePublished: post.published_at,
    dateModified: changedAt(post),
    author,
    publisher: { '@type': 'Organization', name: publisher },
    image: post.poster?.url,
  };
  const book = judged(post);
  if (!book) return { '@context': 'https://schema.org', ...posting };
  const review = {
    '@type': 'Review',
    itemReviewed: { '@type': 'Book', name: book.title, author: book.authors.map(({ name }) => ({ '@type': 'Person', name })) },
    reviewRating: { '@type': 'Rating', ratingValue: post.rating, bestRating: 5, worstRating: 1 },
    author,
    datePublished: post.published_at,
  };
  return { '@context': 'https://schema.org', '@graph': [posting, review] };
}

export function postHead(post: PublicBlogPost, origin: string, siteName: string): PageHead {
  const url = postAddress(post, origin);
  return {
    title: `${post.title} · ${siteName}`,
    description: post.excerpt,
    url,
    siteName,
    language: post.language,
    image: post.poster ? { url: post.poster.url, alt: post.poster.alt } : undefined,
    article: { published: post.published_at, modified: changedAt(post), author: post.author_name },
    linkedData: linkedData(post, url, siteName),
  };
}

export function listHead(
  { title, description, siteName, language }: Readonly<{ title: string; description: string; siteName: string; language: PageHead['language'] }>,
  origin: string,
  picked: PageHead['language'],
  cursor: string | undefined,
): PageHead {
  return { title: `${title} · ${siteName}`, description, url: origin + blogListHref(picked, cursor), siteName, language };
}
