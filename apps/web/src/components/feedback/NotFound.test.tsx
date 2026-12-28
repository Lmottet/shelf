import { screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { aMe, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

describe('an unknown path', () => {
  it('shows "page not found" in French to a French browser', async () => {
    renderApp('/no-such-page', { languages: ['fr-FR', 'fr'] });

    expect(await screen.findByRole('heading', { name: 'Page introuvable' })).toBeInTheDocument();
  });

  it('shows "page not found" in English to an English browser', async () => {
    renderApp('/no-such-page', { languages: ['en-GB', 'en'] });

    expect(await screen.findByRole('heading', { name: 'Page not found' })).toBeInTheDocument();
  });

  it('falls back to French for any other browser language', async () => {
    renderApp('/no-such-page', { languages: ['de-DE', 'de'] });

    expect(await screen.findByRole('heading', { name: 'Page introuvable' })).toBeInTheDocument();
  });

  it('tells assistive technology which language the page is in', async () => {
    renderApp('/no-such-page', { languages: ['en-US'] });

    await screen.findByRole('heading', { name: 'Page not found' });
    expect(document.documentElement).toHaveAttribute('lang', 'en');
  });

  it('offers a way back home', async () => {
    const { router, user } = renderApp('/no-such-page', { languages: ['en-US'] });

    await user.click(await screen.findByRole('link', { name: 'Back to home' }));

    expect(router.state.location.pathname).toBe('/');
  });

  it('is the page’s one main landmark outside the frame', async () => {
    renderApp('/no-such-page', { languages: ['en'] });

    await screen.findByRole('heading', { name: 'Page not found' });
    expect(screen.getAllByRole('main')).toHaveLength(1);
  });

  it('is the page’s one main landmark inside the signed-in frame', async () => {
    server.use(meHandler(aMe({ language: 'en', role: 'admin' })));
    renderApp('/admin/no-such-page', { languages: ['en'] });

    await screen.findByRole('heading', { name: 'Page not found' });
    expect(screen.getByRole('banner')).toBeInTheDocument();
    expect(screen.getAllByRole('main')).toHaveLength(1);
  });
});
