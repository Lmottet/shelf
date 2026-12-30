import { screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import { adminCatalogueReads, adminPages } from '@/test/admin-pages';
import { aMe, aProblem, meHandler } from '@/test/api';
import { aPost, postReads } from '@/test/blog';
import { itemsHandler } from '@/test/library';
import { adminMeetingReads } from '@/test/meetings';
import { memberPages, noDiscordLink } from '@/test/member-pages';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const asAdmin = () => meHandler(aMe({ language: 'en', role: 'admin' }));
const asMember = () => meHandler(aMe({ language: 'en', role: 'member' }));
const en = { languages: ['en'] };

beforeEach(() => {
  server.use(...adminMeetingReads(), ...postReads(() => [aPost()]));
});

const places = [
  { name: 'Meetings', path: '/admin/meetings' },
  { name: 'Blog', path: '/admin/blog' },
  { name: 'Catalogue', path: '/admin/catalogue' },
  { name: 'Members', path: '/admin/members' },
  { name: 'Discord', path: '/admin/discord' },
  { name: 'Leave', path: '/' },
];

async function linksOf(name: string) {
  const nav = await screen.findByRole('navigation', { name });
  return within(nav).getAllByRole('link');
}

async function follow(user: ReturnType<typeof renderApp>['user'], navigation: string, link: string) {
  const nav = await screen.findByRole('navigation', { name: navigation });
  await user.click(within(nav).getByRole('link', { name: link }));
}

const navigationTexts = async () => {
  const links = await linksOf('Navigation');
  return links.map((link) => link.textContent);
};

/** The names of the links marked as the current page. */
const current = (links: HTMLElement[]) => links.filter((link) => link.getAttribute('aria-current') === 'page').map((link) => link.textContent);

const hrefs = (links: HTMLElement[]) => links.map((link) => [link.textContent, link.getAttribute('href')]);

const linksIntoAdmin = () => screen.queryAllByRole('link').filter((link) => link.getAttribute('href')?.startsWith('/admin'));

describe('entering and leaving Admin mode', () => {
  it('goes from Profile to the Meetings, and “Leave” back to the member pages', async () => {
    server.use(asAdmin(), noDiscordLink());
    const { router, user } = renderApp('/profile', en);

    await user.click(await screen.findByRole('link', { name: 'Admin mode' }));

    expect(await screen.findByRole('heading', { level: 1, name: 'Meetings' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/meetings');

    await follow(user, 'Navigation', 'Leave');

    expect(await screen.findByRole('heading', { level: 1, name: 'Reading' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/');
    expect(await navigationTexts()).toContain('My library');
  });

  it('is not offered to other Users', async () => {
    server.use(asMember(), noDiscordLink());
    renderApp('/profile', en);

    await screen.findByRole('heading', { level: 1, name: 'Profile' });

    expect(screen.queryByRole('link', { name: 'Admin mode' })).not.toBeInTheDocument();
  });

  it.each(memberPages)('leaves no Admin link on $path, even for an Admin', async ({ path, en: title }) => {
    server.use(asAdmin(), itemsHandler());
    renderApp(path, en);

    await screen.findByRole('heading', { level: 1, name: title });

    expect(linksIntoAdmin()).toEqual([]);
  });
});

describe('the Admin navigation', () => {
  it('replaces the member one', async () => {
    server.use(asAdmin());
    renderApp('/admin/members', en);

    expect(hrefs(await linksOf('Navigation'))).toEqual(places.map(({ name, path }) => [name, path]));
    expect(screen.getAllByRole('navigation', { name: 'Navigation' })).toHaveLength(1);
  });

  it.each([
    ['/admin/meetings/new', 'Meetings'],
    ['/admin/blog', 'Blog'],
    ['/admin/catalogue/tags', 'Catalogue'],
    ['/admin/catalogue/authors/01936f7e-0000-7000-8000-0000000000a1', 'Catalogue'],
    ['/admin/members', 'Members'],
    ['/admin/discord/songs', 'Discord'],
  ])('marks, at %s, %s', async (path, name) => {
    server.use(asAdmin());
    renderApp(path, en);

    expect(current(await linksOf('Navigation'))).toEqual([name]);
  });
});

describe('every Admin address', () => {
  // Not for the whole file: the member pages share these reads, and their tests expect none.
  beforeEach(() => {
    server.use(...adminCatalogueReads());
  });

  it.each(adminPages)('$path opens a page with its title, in French and in English', async ({ path, fr, en: title }) => {
    server.use(meHandler(aMe({ language: 'fr', role: 'admin' })));
    const french = renderApp(path);
    expect(await screen.findByRole('heading', { level: 1, name: fr })).toBeInTheDocument();
    french.unmount();

    // A reload: the same address, from nothing.
    server.use(asAdmin());
    const { router } = renderApp(path, en);
    expect(await screen.findByRole('heading', { level: 1, name: title })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe(path);
  });

  it.each([
    ['/admin', '/admin/meetings', 'Meetings'],
    ['/admin/catalogue', '/admin/catalogue/books', 'Catalogue'],
  ])('%s redirects to %s', async (path, to, title) => {
    server.use(asAdmin());
    const { router } = renderApp(path, en);

    expect(await screen.findByRole('heading', { level: 1, name: title })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe(to);
  });

  it.each(['/admin/nope', '/admin/catalogue/nope', '/admin/discord/nope'])('says so at %s, inside Admin mode', async (path) => {
    server.use(asAdmin());
    renderApp(path, en);

    expect(await screen.findByRole('heading', { name: 'Page not found' })).toBeInTheDocument();
    expect(await navigationTexts()).toContain('Leave');
    expect(screen.getAllByRole('main')).toHaveLength(1);
  });
});

describe('the tabs of the Catalogue', () => {
  const tabs = [
    { name: 'Books', path: '/admin/catalogue/books' },
    { name: 'Authors', path: '/admin/catalogue/authors' },
    { name: 'Series', path: '/admin/catalogue/series' },
    { name: 'Tags', path: '/admin/catalogue/tags' },
    { name: 'Suggestions', path: '/admin/catalogue/suggestions' },
  ];
  it.each(tabs)('$name has its own address, and is the one marked there', async ({ name, path }) => {
    server.use(asAdmin());
    const { router, user } = renderApp(name === 'Books' ? '/admin/catalogue/tags' : '/admin/catalogue/books', en);

    await follow(user, 'Catalogue sections', name);

    expect(router.state.location.pathname).toBe(path);
    expect(current(await linksOf('Catalogue sections'))).toEqual([name]);
  });
});

// Generated for each menu, and for each drawing of Proxy, so never equal from one render to the next.
const generatedIds = /radix-[^"]+|_r_[0-9a-z]+_/g;

describe('a User who is not an Admin', () => {
  it.each(['/admin', '/admin/catalogue', '/admin/meetings', '/admin/discord/songs', '/admin/nope', ...adminPages.map(({ path }) => path)])(
    'finds nothing at %s, as at a wrong address',
    async (path) => {
      server.use(asMember());
      const wrong = renderApp('/books/01936f7e-0000-7000-8000-0000000000b1/nope', en);
      await screen.findByRole('heading', { name: 'Page not found' });
      const expected = wrong.container.outerHTML;
      wrong.unmount();

      const { router, container } = renderApp(path, en);

      expect(await screen.findByRole('heading', { name: 'Page not found' })).toBeInTheDocument();
      expect(container.outerHTML.replaceAll(generatedIds, '')).toBe(expected.replaceAll(generatedIds, ''));
      expect(router.state.location.pathname).toBe(path);
    },
  );
});

describe('signing in on the way to an Admin address', () => {
  it.each([
    // Google returns to an address the API accepts, else to `/`.
    ['/admin', '/admin', '/admin/meetings'],
    ['/admin/catalogue/authors/01936f7e-0000-7000-8000-0000000000a1', '/', '/admin/catalogue/authors/01936f7e-0000-7000-8000-0000000000a1'],
  ])('brings an Admin back from %s', async (path, fromGoogle, arrival) => {
    server.use(meHandler(aProblem(401, 'unauthenticated')));
    const signedOut = renderApp(path, en);
    await screen.findByRole('link', { name: 'Continue with Google' });
    expect(signedOut.router.state.location.search).toEqual({ redirect: path });
    signedOut.unmount();

    // Back from Google.
    server.use(asAdmin());
    const { router } = renderApp(fromGoogle, en);

    await screen.findByRole('navigation', { name: 'Navigation' });
    await expect.poll(() => router.state.location.pathname).toBe(arrival);
  });
});
