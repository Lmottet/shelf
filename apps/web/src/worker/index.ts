// The Worker (ADR 0013): the public blog as plain HTML, the signed-out redirect on `/`, the
// built assets' caching, and a 404 for a missing file that machines ask for.
// `cloudflare.config.ts` says which paths reach it; the rest are static files.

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

/** A static file, or a 404 where there is none: the assets answer the app's page instead. */
async function file(request: Request, env: Bindings): Promise<Response> {
  const found = await env.ASSETS.fetch(request);
  const isAppPage = found.headers.get('content-type')?.startsWith('text/html');
  return isAppPage ? respond('Not found', 404, { 'content-type': 'text/plain', 'cache-control': 'no-store' }) : found;
}

/**
 * A built file, named after its content, so it never changes. A missing one must not keep the app's
 * page under a script's address.
 */
async function asset(request: Request, env: Bindings): Promise<Response> {
  const built = await file(request, env);
  if (built.status === 404) return built;
  const response = new Response(built.body, built);
  if (built.ok || built.status === 304) response.headers.set('cache-control', 'public, max-age=31536000, immutable');
  return response;
}

async function route(request: Request, env: Bindings): Promise<Response> {
  const address = new URL(request.url);
  const { pathname, search } = address;
  if (request.method !== 'GET' && request.method !== 'HEAD') return env.ASSETS.fetch(request);
  if (pathname === '/') return home(request, env, address);
  if (pathname === '/blog/') return respond(null, 308, { location: `/blog${search}` });
  if (pathname === '/blog' || pathname.startsWith('/blog/')) return blog(request, env, address);
  if (pathname.startsWith('/assets/')) return asset(request, env);
  // Where crawlers and Android look for files: the app's page there reads as a broken one.
  if (pathname === '/sitemap.xml' || pathname.startsWith('/.well-known/')) return file(request, env);
  return env.ASSETS.fetch(request);
}

/** The blog's own addresses, each of which asks the API. */
async function blog(request: Request, env: Bindings, address: URL): Promise<Response> {
  const { pathname, search } = address;
  // A link typed or pasted with a slash at its end names the same Post.
  if (pathname.length > '/blog/'.length && pathname.endsWith('/') && slugPath.test(pathname.slice(0, -1))) {
    return respond(null, 308, { location: `${pathname.slice(0, -1)}${search}` });
  }
  if (pathname === '/blog') return html(await listPage(address));
  if (pathname === blogFeedHref) return xmlDocument(address, 'application/atom+xml', atomFeed);
  if (pathname === '/blog/sitemap.xml') return xmlDocument(address, 'application/xml', sitemap);
  const slug = slugPath.exec(pathname)?.[1];
  return html(slug === undefined ? notFoundPage() : await postPage(address, slug));
}

export default { fetch: route };
