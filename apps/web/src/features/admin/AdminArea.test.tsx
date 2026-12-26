import { screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { aMe, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

describe('the Admin area', () => {
  it('shows Admins a link to it in the frame, which opens the Admin page', async () => {
    server.use(meHandler(aMe({ language: 'en', role: 'admin' })));
    const { router, user } = renderApp('/', { languages: ['en'] });

    const header = await screen.findByRole('banner');
    await user.click(await within(header).findByRole('link', { name: 'Admin' }));

    expect(await screen.findByRole('heading', { name: 'Admin' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin');
  });

  it('opens for an Admin who types its address', async () => {
    server.use(meHandler(aMe({ role: 'admin' })));
    const { router } = renderApp('/admin');

    expect(await screen.findByRole('heading', { name: 'Administration' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Administration' })).toHaveAttribute('aria-current', 'page');
    expect(router.state.location.pathname).toBe('/admin');
  });

  it('shows other Users no link to it', async () => {
    server.use(meHandler(aMe({ language: 'en', role: 'member' })));
    renderApp('/', { languages: ['en'] });

    const header = await screen.findByRole('banner');
    await within(header).findByRole('button', { name: 'Menu: Ada' });
    expect(within(header).queryByRole('link', { name: 'Admin' })).not.toBeInTheDocument();
  });

  it('sends other Users home when they type its address', async () => {
    server.use(meHandler(aMe({ language: 'en', role: 'member' })));
    const { router } = renderApp('/admin', { languages: ['en'] });

    expect(await screen.findByRole('heading', { name: 'Home' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/');
    expect(screen.queryByRole('heading', { name: 'Admin' })).not.toBeInTheDocument();
  });
});
