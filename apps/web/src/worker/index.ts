// The Worker (ADR 0013): the public blog as plain HTML, the signed-out redirect on `/`, and the
// built assets' caching. `cloudflare.config.ts` says which paths reach it; the rest are static files.

import { listPublicPosts } from '@/domain/blog/public';
import { blogFeedHref } from '@/features/blog/links';
import { hasMemberMarker, memberCookie } from '@/libs/cookies/member-marker';
import { blogPolicy, commonHeaders } from '@/libs/page-headers';

import { atomFeed, sitemap } from './feeds';
import { listPage, notFoundPage, postPage, type Page } from './Pages';
import { cached, logLoadFailure } from './policy';

export interface Bindings {
  /** The built web app. */
  ASSETS: { fetch: (request: Request | URL) => Promise<Response> };
  /** How often one reader may make the Worker ask the API (cloudflare.config.ts). */
  READS: { limit: (options: { key: string }) => Promise<{ success: boolean }> };
}

/** As the API's slugs are (apps/api/src/blog/slug.rs): nothing else goes into its address. */
const slugPath = /^\/blog\/([a-z0-9]+(?:-[a-z0-9]+)*)$/;

/** How long `/` waits to learn whether there is a Post, before serving the app. */
const homePatience = 3000;

/** Every response the Worker writes itself goes through here: `_headers` sets nothing on those. */
function respond(body: string | null, status: number, init: Record<string, string>) {
  return new Response(body, { status, headers: { ...init, ...commonHeaders, 'content-security-policy': blogPolicy } });
}

const html = (page: Page) => respond(page.html, page.status, { 'content-type': 'text/html; charset=utf-8', 'cache-control': page.cacheControl });

async function xmlDocument(address: URL, type: string, write: (origin: string) => Promise<string>) {
  try {
    const body = await write(address.origin);
    return respond(body, 200, { 'content-type': `${type}; charset=utf-8`, 'cache-control': cached });
  } catch (error) {
    logLoadFailure(address, error);
    return respond('', 503, { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'no-store' });
  }
}

/**
 * Whether this reader may make the API work once more. The API limits by address, and sees one for
 * every reader of the blog, so one of them must not spend what all share.
 */
async function isAllowed(request: Request, env: Bindings): Promise<boolean> {
  const { success } = await env.READS.limit({ key: request.headers.get('cf-connecting-ip') ?? 'unknown' });
  return success;
}

const tooMany = () =>
  respond('Too many requests', 429, { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'no-store', 'retry-after': '60' });

/** How long an isolate goes on with its answer about there being a Post. */
const remembered = 5 * 60_000;

// Per set of bindings, so per isolate.
const postsSeen = new WeakMap<Bindings, { any: boolean; until: number }>();

async function hasPosts(env: Bindings): Promise<boolean> {
  const seen = postsSeen.get(env);
  if (seen && Date.now() < seen.until) return seen.any;
  try {
    const { posts } = await listPublicPosts({}, AbortSignal.timeout(homePatience));
    postsSeen.set(env, { any: posts.length > 0, until: Date.now() + remembered });
    return posts.length > 0;
  } catch (error) {
    console.error('could not tell whether the blog has a Post', { error: String(error) });
    return false;
  }
}

/** `/` only decides: a member's browser gets the app, any other the blog, once it has a Post. */
async function home(request: Request, env: Bindings, address: URL): Promise<Response> {
  const isMember = hasMemberMarker(request.headers.get('cookie') ?? '');
  // A member is not made to wait for the API.
  if (!isMember && (await hasPosts(env))) {
    return respond(null, 302, { location: '/blog', 'cache-control': 'private, no-store' });
  }
  const app = await env.ASSETS.fetch(request);
  const response = new Response(app.body, app);
  response.headers.set('cache-control', 'private, no-cache');
  // Written again on each visit: Safari shortens the life of a cookie a script wrote.
  if (isMember) response.headers.append('set-cookie', memberCookie(address.protocol === 'https:'));
  return response;
}

/**
 * A built file, named after its content, so it never changes. A missing one answers the app's page,
 * which would be kept under a script's address: it is a 404 instead.
 */
async function asset(request: Request, env: Bindings): Promise<Response> {
  const file = await env.ASSETS.fetch(request);
  if (file.headers.get('content-type')?.startsWith('text/html')) {
    return respond('Not found', 404, { 'content-type': 'text/plain', 'cache-control': 'no-store' });
  }
  const response = new Response(file.body, file);
  if (file.ok || file.status === 304) response.headers.set('cache-control', 'public, max-age=31536000, immutable');
  return response;
}

async function route(request: Request, env: Bindings): Promise<Response> {
  const address = new URL(request.url);
  const { pathname, search } = address;
  if (request.method !== 'GET' && request.method !== 'HEAD') return env.ASSETS.fetch(request);
  if (pathname === '/') return home(request, env, address);
  if (pathname === '/blog/') return respond(null, 308, { location: `/blog${search}` });
  if (pathname === '/blog' || pathname.startsWith('/blog/')) return blog(request, env, address);
  return pathname.startsWith('/assets/') ? asset(request, env) : env.ASSETS.fetch(request);
}

/** The blog's own addresses, each of which asks the API. */
async function blog(request: Request, env: Bindings, address: URL): Promise<Response> {
  const { pathname, search } = address;
  // A link typed or pasted with a slash at its end names the same Post.
  if (pathname.length > '/blog/'.length && pathname.endsWith('/') && slugPath.test(pathname.slice(0, -1))) {
    return respond(null, 308, { location: `${pathname.slice(0, -1)}${search}` });
  }
  if (!(await isAllowed(request, env))) return tooMany();
  if (pathname === '/blog') return html(await listPage(address));
  if (pathname === blogFeedHref) return xmlDocument(address, 'application/atom+xml', atomFeed);
  if (pathname === '/blog/sitemap.xml') return xmlDocument(address, 'application/xml', sitemap);
  const slug = slugPath.exec(pathname)?.[1];
  return html(slug === undefined ? notFoundPage() : await postPage(address, slug));
}

export default { fetch: route };
