import { screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { aMe, meHandler } from '@/test/api';
import { anItem, fakeLibrary, itemsHandler } from '@/test/library';
import { memberPages } from '@/test/member-pages';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const signedIn = () => meHandler(aMe({ language: 'en' }));
const en = { languages: ['en'] };

const places = [
  { name: 'Home', path: '/', heading: 'Reading' },
  { name: 'My library', path: '/library', heading: 'My library' },
  { name: 'The group', path: '/group', heading: 'The group' },
  { name: 'Book club', path: '/meetings', heading: 'Book club' },
  { name: 'Stats', path: '/stats', heading: 'Stats' },
];

async function linksOf(name: string) {
  const nav = await screen.findByRole('navigation', { name });
  return within(nav).getAllByRole('link');
}

async function follow(user: ReturnType<typeof renderApp>['user'], navigation: string, link: string) {
  const nav = await screen.findByRole('navigation', { name: navigation });
  await user.click(within(nav).getByRole('link', { name: link }));
}

/** The names of the links marked as the current page. */
const current = (links: HTMLElement[]) => links.filter((link) => link.getAttribute('aria-current') === 'page').map((link) => link.textContent);

describe('the member navigation', () => {
  it.each(places)('leads to $name and marks it as the current one', async ({ name, path, heading }) => {
    server.use(itemsHandler(), signedIn());
    const { router, user } = renderApp(path === '/' ? '/stats' : '/', en);

    await follow(user, 'Navigation', name);

    expect(await screen.findByRole('heading', { level: 1, name: heading })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe(path);
    expect(current(await linksOf('Navigation'))).toEqual([name]);
  });

  it('holds the five places, once', async () => {
    server.use(itemsHandler(), signedIn());
    renderApp('/', en);

    const links = await linksOf('Navigation');

    expect(links.map((link) => [link.textContent, link.getAttribute('href')])).toEqual(places.map(({ name, path }) => [name, path]));
  });

  it.each([
    ['/?shelf=2', 'Home'],
    ['/library/wishlist', 'My library'],
    ['/meetings/01936f7e-0000-7000-8000-0000000000c1', 'Book club'],
  ])('marks, at %s, %s', async (path, name) => {
    server.use(itemsHandler(), signedIn());
    renderApp(path, en);

    expect(current(await linksOf('Navigation'))).toEqual([name]);
  });
});

describe('“Add”', () => {
  it.each(memberPages)('is not in the header at $path', async ({ path, en: title }) => {
    server.use(itemsHandler(), signedIn());
    renderApp(path, en);
    await screen.findByRole('heading', { level: 1, name: title });

    expect(within(screen.getByRole('banner')).queryByRole('link', { name: 'Add' })).not.toBeInTheDocument();
  });

  it.each([
    { path: '/library', ownership: 'owned', href: '/library/add' },
    { path: '/library/wishlist', ownership: 'wishlist', href: '/library/add?as=wishlist' },
  ] as const)('stays on $path once it holds a book', async ({ path, ownership, href }) => {
    fakeLibrary(anItem('Piranesi', { ownership }));
    renderApp(path, en);

    expect(await screen.findByRole('link', { name: 'Add a book' })).toHaveAttribute('href', href);
  });
});

describe('every member address', () => {
  it.each(memberPages)('$path opens a page with its title, in French and in English', async ({ path, fr, en: title }) => {
    server.use(itemsHandler(), meHandler(aMe({ language: 'fr' })));
    const french = renderApp(path);
    expect(await screen.findByRole('heading', { level: 1, name: fr })).toBeInTheDocument();
    french.unmount();

    // A reload: the same address, from nothing.
    server.use(itemsHandler(), signedIn());
    const { router } = renderApp(path, en);
    expect(await screen.findByRole('heading', { level: 1, name: title })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe(path);
  });
});

describe('the tabs of My library', () => {
  const tabs = [
    { name: 'Books', path: '/library' },
    { name: 'Wishlist', path: '/library/wishlist' },
    { name: 'Loans', path: '/library/loans' },
    { name: 'Quotes', path: '/library/quotes' },
  ];
  it.each(tabs)('$name has its own address, and is the one marked there', async ({ name, path }) => {
    server.use(itemsHandler(), signedIn());
    const { router, user } = renderApp(path === '/library' ? '/library/quotes' : '/library', en);

    await follow(user, 'Library sections', name);

    expect(router.state.location.pathname).toBe(path);
    expect(current(await linksOf('Library sections'))).toEqual([name]);
  });

  it('are not on the pages that add a book', async () => {
    server.use(itemsHandler(), signedIn());
    renderApp('/library/add', en);

    await screen.findByRole('heading', { level: 1, name: 'Add a book' });

    expect(screen.queryByRole('navigation', { name: 'Library sections' })).not.toBeInTheDocument();
  });
});

describe('the user menu', () => {
  it('has Profile, Blog and Sign out, Blog being a plain link to /blog', async () => {
    server.use(itemsHandler(), signedIn());
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Menu: Ada' }));
    const items = await screen.findAllByRole('menuitem');

    expect(items.map((item) => item.textContent)).toEqual(['Profile', 'Blog', 'Sign out']);
    expect(items[1]).toHaveAttribute('href', '/blog');
  });
});

describe('the header', () => {
  it('has no language switcher', async () => {
    server.use(itemsHandler(), signedIn());
    renderApp('/', en);

    const header = await screen.findByRole('banner');
    await within(header).findByRole('button', { name: 'Menu: Ada' });

    expect(within(header).queryByRole('button', { name: 'EN (Language: English)' })).not.toBeInTheDocument();
  });
});
