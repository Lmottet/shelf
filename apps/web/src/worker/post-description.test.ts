import { describe, expect, it } from 'vitest';

import type { BlogReference, PublicBlogPost } from '@shelf/contract/model';

import { feedEntry, postHead, sitemapEntry } from './post-description';

const post: PublicBlogPost = {
  slug: 'germinal',
  title: 'Germinal',
  language: 'fr',
  excerpt: 'Une mine.',
  author_name: 'Lio',
  published_at: '2026-12-01T10:00:00Z',
  rating: 4,
  body: '',
  references: [],
};

const book = (id: string): BlogReference => ({
  kind: 'edition',
  edition: { id, title: 'Germinal', authors: [{ id: 'a', name: 'Zola' }], series: [] },
});

const dataOf = (changes: Partial<PublicBlogPost>) =>
  JSON.stringify(postHead({ ...post, ...changes }, 'https://hexbound.test', 'Hexbound').linkedData);

describe('what a Post says to machines', () => {
  it('gives the page, the feed and the sitemap one address and one date of change', () => {
    const edited = { ...post, updated_at: '2026-12-05T10:00:00Z' };
    const head = postHead(edited, 'https://hexbound.test', 'Hexbound');
    const address = 'https://hexbound.test/blog/germinal';

    expect(head.url).toBe(address);
    expect(head.article?.modified).toBe(edited.updated_at);
    expect(feedEntry(edited, 'https://hexbound.test')).toContain(`<id>${address}</id>`);
    expect(feedEntry(edited, 'https://hexbound.test')).toContain(`<updated>${edited.updated_at}</updated>`);
    expect(sitemapEntry(edited, 'https://hexbound.test')).toBe(`<url><loc>${address}</loc><lastmod>${edited.updated_at}</lastmod></url>`);
  });

  it('describes a Post, with no review of no book', () => {
    expect(dataOf({})).toContain('"@type":"BlogPosting"');
    expect(dataOf({})).not.toContain('"Review"');
  });

  it('reviews the one book a rated Post names', () => {
    const data = dataOf({ references: [book('one')] });
    expect(data).toContain('"@type":"Review"');
    expect(data).toContain('"ratingValue":4');
  });

  it('reviews nothing when the verdict could be for either of two books', () => {
    expect(dataOf({ references: [book('one'), book('two')] })).not.toContain('"Review"');
  });

  it('reviews nothing without a rating', () => {
    expect(dataOf({ rating: null, references: [book('one')] })).not.toContain('"Review"');
  });
});
