import { screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { aProblem, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

// The first three tests start with the API no handlers, and an unhandled request fails: the page must not
// need it, since it is read signed out and while the API may be asleep.
describe('the privacy page', () => {
  it('says in French who is responsible and how to reach them', async () => {
    const { router } = renderApp('/privacy');

    expect(await screen.findByRole('heading', { level: 1, name: 'Confidentialité' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/privacy');
    expect(screen.getByText(/Les administrateurs de Hexbound sont responsables/)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'privacy@hexbound.page' })).toHaveAttribute('href', 'mailto:privacy@hexbound.page');
  });

  it('is in English for an English browser', async () => {
    renderApp('/privacy', { languages: ['en'] });

    expect(await screen.findByRole('heading', { level: 1, name: 'Privacy' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { level: 2, name: 'Who has access' })).toBeInTheDocument();
    expect(screen.getByText(/notes included/)).toBeInTheDocument();
  });

  it('leads back into the app', async () => {
    const { router, user } = renderApp('/privacy', { languages: ['en'] });

    const back = await screen.findByRole('link', { name: 'Home' });
    server.use(meHandler(aProblem(401, 'unauthenticated')));
    await user.click(back);

    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/login');
  });

  it('is linked from the sign-in screen', async () => {
    server.use(meHandler(aProblem(401, 'unauthenticated')));
    const { router, user } = renderApp('/login', { languages: ['en'] });

    await user.click(await screen.findByRole('link', { name: 'Privacy' }));

    expect(await screen.findByRole('heading', { level: 1, name: 'Privacy' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/privacy');
  });
});
