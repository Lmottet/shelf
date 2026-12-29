import type { Language } from '@shelf/contract/model';
import { ApiError } from '@shelf/shared';

import { getPublicPost, listPublicPosts } from '@/domain/blog/public';
import { BlogList } from '@/features/blog/BlogList';
import { BlogPost } from '@/features/blog/BlogPost';
import { BlogLoadFailure, BlogNotFound } from '@/features/blog/BlogStates';
import { blogListHref, blogPostHref } from '@/features/blog/links';
import { createStaticI18n } from '@/libs/i18n';

import { renderDocument, type PageHead } from './Document';
import { renderMarkdown } from './markdown';

import '@/components/i18n';
import '@/features/blog/i18n';
import '@/features/library-item/i18n';

/** How long a page waits for the API before saying it can't load. */
const patience = 15_000;

/** What the API's own answers say (apps/api/src/blog/public.rs): a change shows within minutes. */
const cached = 'public, max-age=300, stale-while-revalidate=86400';

export interface Page {
  html: string;
  status: number;
  cacheControl: string;
}

const found = (html: string): Page => ({ html, status: 200, cacheControl: cached });

export function notFoundPage(language: Language = 'fr'): Page {
  const instance = createStaticI18n(language);
  const head = { title: instance.t('blog:notFound.title') };
  return { html: renderDocument(instance, head, <BlogNotFound />), status: 404, cacheControl: 'no-store' };
}

/** A missing Post or an address the API can't read is "not found"; anything else, "can't load". */
function failurePage(error: unknown, address: URL, language: Language): Page {
  if (error instanceof ApiError && (error.status === 404 || error.status === 400)) return notFoundPage(language);
  console.error('the blog could not load', { path: address.pathname, error: String(error) });
  const instance = createStaticI18n(language);
  const head = { title: instance.t('blog:loadFailed') };
  return {
    html: renderDocument(instance, head, <BlogLoadFailure href={address.pathname + address.search} />),
    status: 503,
    cacheControl: 'no-store',
  };
}

export async function listPage(address: URL): Promise<Page> {
  const asked = address.searchParams.get('language');
  if (asked !== null && asked !== 'fr' && asked !== 'en') return notFoundPage();
  const picked = asked ?? undefined;
  const cursor = address.searchParams.get('cursor') ?? undefined;
  try {
    const { posts, next_cursor } = await listPublicPosts({ language: picked, cursor }, AbortSignal.timeout(patience));
    const instance = createStaticI18n(picked ?? 'fr');
    const head: PageHead = {
      title: `${instance.t('blog:title')} · ${instance.t('app:appName')}`,
      url: address.origin + blogListHref(picked, cursor),
    };
    return found(renderDocument(instance, head, <BlogList posts={posts} picked={picked} nextCursor={next_cursor} />));
  } catch (error) {
    return failurePage(error, address, picked ?? 'fr');
  }
}

export async function postPage(address: URL, slug: string): Promise<Page> {
  try {
    const post = await getPublicPost(slug, AbortSignal.timeout(patience));
    const instance = createStaticI18n(post.language);
    const head: PageHead = {
      title: `${post.title} · ${instance.t('app:appName')}`,
      description: post.excerpt,
      url: address.origin + blogPostHref(post.slug),
      image: post.poster?.url,
      kind: 'article',
    };
    const html = renderDocument(instance, head, <BlogPost post={post} bodyHtml={renderMarkdown(post.body)} />);
    return found(html);
  } catch (error) {
    return failurePage(error, address, 'fr');
  }
}
