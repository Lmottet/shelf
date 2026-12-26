import { screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { NNBSP } from '@shelf/shared';

import { aMe, aProblem, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const signedOut = () => meHandler(aProblem(401, 'unauthenticated'));

describe('the language switcher', () => {
  it('on /login, switches every visible string to the chosen language', async () => {
    server.use(signedOut());
    const { user } = renderApp('/login', { languages: ['fr-FR', 'fr'] });
    // Domain terms come from the shared `domain` namespace, lower-cased inside a sentence.
    expect(await screen.findByText('On se connecte, et on retrouve sa bibliothèque.')).toBeInTheDocument();

    await user.click(await screen.findByRole('button', { name: `FR (Langue${NNBSP}: Français)` }));
    await user.click(await screen.findByRole('menuitemradio', { name: 'English' }));

    expect(await screen.findByRole('link', { name: 'Sign in with Google' })).toBeInTheDocument();
    expect(screen.getByText('Sign in to get to your library.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'EN (Language: English)' })).toBeInTheDocument();
    expect(document.documentElement).toHaveAttribute('lang', 'en');
  });

  it('in the signed-in frame, works from the keyboard and switches the shared domain and error strings too', async () => {
    server.use(meHandler(aMe()));
    const { user, i18n } = renderApp('/', { languages: ['fr-FR', 'fr'] });
    const header = await screen.findByRole('banner');
    await screen.findByRole('heading', { name: 'Accueil' });

    within(header)
      .getByRole('button', { name: `FR (Langue${NNBSP}: Français)` })
      .focus();
    await user.keyboard('{Enter}');
    await screen.findByRole('menuitemradio', { name: 'Français', checked: true });
    await user.keyboard('{ArrowDown}{Enter}');

    expect(await screen.findByRole('heading', { name: 'Home' })).toBeInTheDocument();
    expect(within(header).getByRole('button', { name: 'Menu: Ada' })).toBeInTheDocument();
    expect(within(header).getByRole('button', { name: 'EN (Language: English)' })).toBeInTheDocument();
    // No screen shows them yet; they live in the same i18n instance, under @shelf/shared's namespaces.
    expect(i18n.t('domain:library')).toBe('Library');
    expect(i18n.t('errors:network')).toBe('Can’t reach the server. Check your connection and try again.');
  });

  it('with nothing saved, shows the browser’s language, French for any other', async () => {
    server.use(signedOut());
    const english = renderApp('/login', { languages: ['en-GB', 'en'] });
    expect(await screen.findByRole('button', { name: 'EN (Language: English)' })).toBeInTheDocument();
    english.unmount();

    renderApp('/login', { languages: ['de-DE', 'de'] });
    expect(await screen.findByRole('button', { name: `FR (Langue${NNBSP}: Français)` })).toBeInTheDocument();
  });

  it('keeps the choice across reloads, over the browser’s language', async () => {
    server.use(signedOut());
    const first = renderApp('/login', { languages: ['en-US', 'en'] });
    await first.user.click(await screen.findByRole('button', { name: 'EN (Language: English)' }));
    await first.user.click(await screen.findByRole('menuitemradio', { name: 'Français' }));
    await screen.findByRole('link', { name: 'Se connecter avec Google' });
    first.unmount();

    renderApp('/login', { languages: ['en-US', 'en'] });

    expect(await screen.findByRole('link', { name: 'Se connecter avec Google' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: `FR (Langue${NNBSP}: Français)` })).toBeInTheDocument();
  });
});
