// The Worker (ADR 0013): the public blog as plain HTML, the signed-out redirect on `/`, and the
// built assets' caching. `cloudflare.config.ts` says which paths reach it; the rest are static files.

import { listPublicPosts } from '@/domain/blog/public';
import { hasMemberMarker, memberCookie } from '@/utils/member-marker';

import { atomFeed, sitemap } from './feeds';
import { listPage, notFoundPage, postPage, type Page } from './Pages';

export interface Bindings {
  /** The built web app. */
  ASSETS: { fetch: (request: Request | URL) => Promise<Response> };
}

/** `_headers` sets these on the assets, never on what a Worker writes: they are copied over. */
const securityHeaderNames = [
  'content-security-policy',
  'permissions-policy',
  'referrer-policy',
  'strict-transport-security',
  'x-content-type-options',
  'x-frame-options',
];

/** As the API's slugs are (apps/api/src/blog/slug.rs): nothing else goes into its address. */
const slugPath = /^\/blog\/([a-z0-9]+(?:-[a-z0-9]+)*)$/;

/** How long `/` waits to learn whether there is a Post, before serving the app. */
const homePatience = 3000;

async function respond(env: Bindings, address: URL, body: string, status: number, type: string, cacheControl: string) {
  const shell = await env.ASSETS.fetch(new URL('/', address));
  const headers = new Headers({ 'content-type': type, 'cache-control': cacheControl });
  for (const name of securityHeaderNames) {
    const value = shell.headers.get(name);
    if (value !== null) headers.set(name, value);
  }
  return new Response(body, { status, headers });
}

const html = (env: Bindings, address: URL, page: Page) =>
  respond(env, address, page.html, page.status, 'text/html; charset=utf-8', page.cacheControl);

async function xmlDocument(env: Bindings, address: URL, type: string, write: (origin: string) => Promise<string>) {
  try {
    const body = await write(address.origin);
    return await respond(env, address, body, 200, `${type}; charset=utf-8`, 'public, max-age=300, stale-while-revalidate=86400');
  } catch (error) {
    console.error('the blog could not load', { path: address.pathname, error: String(error) });
    return respond(env, address, '', 503, 'text/plain; charset=utf-8', 'no-store');
  }
}

async function hasPosts(): Promise<boolean> {
  try {
    const { posts } = await listPublicPosts({}, AbortSignal.timeout(homePatience));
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
  if (!isMember && (await hasPosts())) {
    return new Response(null, { status: 302, headers: { location: '/blog', 'cache-control': 'private, no-store' } });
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
    return new Response('Not found', { status: 404, headers: { 'content-type': 'text/plain', 'cache-control': 'no-store' } });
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
  if (pathname === '/blog') return html(env, address, await listPage(address));
  if (pathname === '/blog/') return new Response(null, { status: 308, headers: { location: `/blog${search}` } });
  if (pathname === '/blog/feed.xml') return xmlDocument(env, address, 'application/atom+xml', atomFeed);
  if (pathname === '/blog/sitemap.xml') return xmlDocument(env, address, 'application/xml', sitemap);
  if (pathname.startsWith('/blog/')) {
    const slug = slugPath.exec(pathname)?.[1];
    return html(env, address, slug === undefined ? notFoundPage() : await postPage(address, slug));
  }
  return pathname.startsWith('/assets/') ? asset(request, env) : env.ASSETS.fetch(request);
}

export default { fetch: route };
