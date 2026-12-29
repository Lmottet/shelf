// The Worker at its own HTTP boundary (ADR 0013): a request in, a response out, MSW playing the
// API and a stand-in the built assets.
import { http, HttpResponse } from 'msw';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { getGetBlogPostUrl, getListBlogPostsUrl } from '@shelf/contract';
import type { BlogPostSummary, PublicBlogPost } from '@shelf/contract/model';

import { apiUrl, aProblem } from '@/test/api';
import { server } from '@/test/server';

import worker, { type Bindings } from './index';

const post: PublicBlogPost = {
  slug: 'winter-reading',
  title: 'Winter <reading> & "tea"',
  excerpt: 'Three books for long evenings.',
  language: 'en',
  author_name: 'Ada',
  published_at: '2026-12-01T10:00:00Z',
  updated_at: null,
  rating: null,
  poster: { url: 'https://images.test/poster.jpg', alt: 'A lamp' },
  body: '## Why\n\nBecause. <script>alert(1)</script> [no](javascript:alert(1))',
  references: [],
};

const app = '<!doctype html><div id="app"></div>';

const assets: Bindings['ASSETS'] = {
  fetch: (request) => {
    const { pathname } = new URL(request instanceof Request ? request.url : request);
    const isStyle = pathname === '/assets/index.css';
    return Promise.resolve(new Response(isStyle ? 'body{}' : app, { headers: { 'content-type': isStyle ? 'text/css' : 'text/html' } }));
  },
};

/** The readers the Worker counted, and those it now refuses. */
const counted: string[] = [];
const refused = new Set<string>();

const bindings = (): Bindings => ({
  ASSETS: assets,
  READS: {
    limit: ({ key }) => {
      counted.push(key);
      return Promise.resolve({ success: !refused.has(key) });
    },
  },
});

// New for each test: the Worker remembers what it learnt for one set of bindings.
const current = { env: bindings() };

beforeEach(() => {
  counted.length = 0;
  refused.clear();
  current.env = bindings();
});

const ask = (path: string, headers?: Record<string, string>) => worker.fetch(new Request(`https://hexbound.test${path}`, { headers }), current.env);

async function textOf(path: string) {
  const response = await ask(path);
  return response.text();
}

const parse = (text: string, type: DOMParserSupportedType = 'text/html') => new DOMParser().parseFromString(text, type);

const listUrl = apiUrl(getListBlogPostsUrl());

const posts = (summaries: BlogPostSummary[]) => http.get(listUrl, () => HttpResponse.json({ posts: summaries, next_cursor: null }));

const aPost = http.get(apiUrl(getGetBlogPostUrl(post.slug)), () => HttpResponse.json(post));

const failing = (path: string, status: 404 | 500, code: 'not_found' | 'internal') =>
  http.get(apiUrl(path), () => HttpResponse.json(aProblem(status, code), { status, headers: { 'content-type': 'application/problem+json' } }));

beforeEach(() => {
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

describe('a Post', () => {
  it('is a whole page in its own language, with what a link preview needs', async () => {
    server.use(aPost);
    const response = await ask('/blog/winter-reading');
    const body = await response.text();
    const page = parse(body);

    expect(response.status).toBe(200);
    expect(response.headers.get('cache-control')).toBe('public, max-age=300, stale-while-revalidate=86400');
    expect(response.headers.get('content-security-policy')).toContain("script-src 'none'");
    expect(response.headers.get('x-content-type-options')).toBe('nosniff');
    expect(page.documentElement.lang).toBe('en');
    expect(page.querySelector('h1')?.textContent).toBe(post.title);
    expect(page.querySelector(':scope .blog-prose > h2')?.textContent).toBe('Why');
    expect(page.querySelector('meta[property="og:image"]')?.getAttribute('content')).toBe('https://images.test/poster.jpg');
    expect(page.querySelector('link[rel="canonical"]')?.getAttribute('href')).toBe('https://hexbound.test/blog/winter-reading');
    expect(page.querySelector('style')?.textContent).toContain('prefers-color-scheme: dark');
    // Raw HTML in the text stays text, and a script address makes no link.
    expect(page.querySelector('script:not([type="application/ld+json"])')).toBeNull();
    expect(page.querySelector('a[href^="javascript"]')).toBeNull();
  });

  it('keeps a title inside the data written for search engines', async () => {
    const title = '</script><b>Winter</b>';
    const address = apiUrl(getGetBlogPostUrl(post.slug));
    server.use(http.get(address, () => HttpResponse.json({ ...post, title })));
    const page = parse(await textOf('/blog/winter-reading'));

    expect(page.querySelector('b')).toBeNull();
    const data = page.querySelector('script[type="application/ld+json"]')?.textContent ?? '';
    expect(JSON.parse(data)).toMatchObject({ '@type': 'BlogPosting', headline: title });
  });

  it('that the API does not have is not found, and leads to the list', async () => {
    server.use(failing(getGetBlogPostUrl('gone'), 404, 'not_found'));
    const response = await ask('/blog/gone');

    expect(response.status).toBe(404);
    expect(response.headers.get('cache-control')).toBe('no-store');
    expect(await response.text()).toContain('href="/blog"');
  });

  it('asks the API nothing for an address that is no slug', async () => {
    const response = await ask('/blog/Not%2Fa%20slug');
    expect(response.status).toBe(404);
  });

  it('that cannot be loaded offers to try again', async () => {
    server.use(failing(getGetBlogPostUrl('winter-reading'), 500, 'internal'));
    const response = await ask('/blog/winter-reading');

    expect(response.status).toBe(503);
    expect(response.headers.get('cache-control')).toBe('no-store');
    expect(await response.text()).toContain('href="/blog/winter-reading"');
  });
});

describe('an address with a slash at its end', () => {
  it.each([
    ['/blog/winter-reading/', '/blog/winter-reading'],
    ['/blog/?language=en', '/blog?language=en'],
  ])('leads %s to the address without it', async (asked, led) => {
    const response = await ask(asked);
    expect(response.status).toBe(308);
    expect(response.headers.get('location')).toBe(led);
  });
});

describe('the list', () => {
  it('asks for the chosen language and page', async () => {
    let asked = '';
    server.use(
      http.get(listUrl, ({ request }) => {
        asked = new URL(request.url).search;
        return HttpResponse.json({ posts: [post], next_cursor: 'older' });
      }),
    );
    const response = await ask('/blog?language=en&cursor=abc');

    expect(asked).toBe('?language=en&cursor=abc');
    expect(await response.text()).toContain('href="/blog?language=en&amp;cursor=older"');
  });

  it('does not find a page address the API cannot read', async () => {
    server.use(
      http.get(listUrl, () =>
        HttpResponse.json(aProblem(400, 'validation'), { status: 400, headers: { 'content-type': 'application/problem+json' } }),
      ),
    );
    const response = await ask('/blog?cursor=junk');
    expect(response.status).toBe(404);
  });

  it('refuses a language that does not exist', async () => {
    const response = await ask('/blog?language=de');
    expect(response.status).toBe(404);
  });
});

describe('the feed and the sitemap', () => {
  it('writes the feed as XML, excerpts only', async () => {
    server.use(posts([post]));
    const response = await ask('/blog/feed.xml');
    const body = await response.text();
    const feed = parse(body, 'application/xml');

    expect(response.headers.get('content-type')).toBe('application/atom+xml; charset=utf-8');
    expect(feed.querySelector(':scope entry > title')?.textContent).toBe(post.title);
    expect(feed.querySelector(':scope entry > summary')?.textContent).toBe(post.excerpt);
    expect(feed.querySelector(':scope entry > content')).toBeNull();
  });

  it.each(['/blog/feed.xml', '/blog/sitemap.xml'])('answers 503 for %s when the API fails', async (path) => {
    server.use(failing(getListBlogPostsUrl(), 500, 'internal'));
    const response = await ask(path);
    expect(response.status).toBe(503);
    expect(response.headers.get('cache-control')).toBe('no-store');
  });

  it('says so in the logs when there are too many Posts for the sitemap', async () => {
    server.use(http.get(listUrl, () => HttpResponse.json({ posts: [post], next_cursor: 'more' })));
    const response = await ask('/blog/sitemap.xml');
    expect(response.status).toBe(200);
    expect(console.error).toHaveBeenCalledWith('the sitemap leaves out the oldest Posts', { pages: 40 });
  });

  it('follows every page of the list into the sitemap', async () => {
    server.use(
      http.get(listUrl, ({ request }) => {
        const isFirst = !new URL(request.url).searchParams.has('cursor');
        return HttpResponse.json({ posts: [{ ...post, slug: isFirst ? 'new' : 'old' }], next_cursor: isFirst ? 'more' : null });
      }),
    );
    const sitemap = await textOf('/blog/sitemap.xml');

    expect(sitemap).toContain('<loc>https://hexbound.test/blog/new</loc>');
    expect(sitemap).toContain('<loc>https://hexbound.test/blog/old</loc>');
  });
});

describe('the home address', () => {
  it('sends a browser with no member marker to the blog, once it has a Post', async () => {
    server.use(posts([post]));
    const response = await ask('/');

    expect(response.status).toBe(302);
    expect(response.headers.get('location')).toBe('/blog');
    expect(response.headers.get('cache-control')).toBe('private, no-store');
    expect(response.headers.get('content-security-policy')).toContain("script-src 'none'");
  });

  it('asks once, then remembers that there is a Post', async () => {
    let asked = 0;
    server.use(
      http.get(listUrl, () => {
        asked += 1;
        return HttpResponse.json({ posts: [post], next_cursor: null });
      }),
    );
    await ask('/');
    const again = await ask('/');

    expect(again.status).toBe(302);
    expect(asked).toBe(1);
  });

  it('serves the app while the blog is empty', async () => {
    server.use(posts([]));
    expect(await textOf('/')).toBe(app);
  });

  it('serves the app when the API does not answer', async () => {
    server.use(failing(getListBlogPostsUrl(), 500, 'internal'));
    expect(await textOf('/')).toBe(app);
  });

  it('serves a member the app without asking, and renews the marker', async () => {
    const response = await ask('/', { cookie: 'other=2; shelf_member=1' });

    expect(await response.text()).toBe(app);
    expect(response.headers.get('cache-control')).toBe('private, no-cache');
    expect(response.headers.get('set-cookie')).toContain('shelf_member=1; Path=/; Max-Age=34560000');
  });
});

describe('a built file', () => {
  it('is kept for good', async () => {
    const response = await ask('/assets/index.css');
    expect(response.headers.get('cache-control')).toBe('public, max-age=31536000, immutable');
  });

  it('that is missing is a 404, not the app’s page', async () => {
    const response = await ask('/assets/gone.js');
    expect(response.status).toBe(404);
    expect(response.headers.get('content-security-policy')).toContain("script-src 'none'");
  });
});

describe('a reader who asks for too much', () => {
  it('is refused without the API being asked', async () => {
    refused.add('203.0.113.7');
    const response = await ask('/blog/anything', { 'cf-connecting-ip': '203.0.113.7' });

    expect(response.status).toBe(429);
    expect(response.headers.get('retry-after')).toBe('60');
    expect(response.headers.get('cache-control')).toBe('no-store');
    expect(counted).toEqual(['203.0.113.7']);
  });

  it('leaves the others reading', async () => {
    refused.add('203.0.113.7');
    server.use(aPost);
    const response = await ask('/blog/winter-reading', { 'cf-connecting-ip': '198.51.100.1' });
    expect(response.status).toBe(200);
  });
});
