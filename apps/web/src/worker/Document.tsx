import type { ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

import type { i18n } from 'i18next';
import { I18nextProvider } from 'react-i18next';

import tokens from '@shelf/shared/tokens.css?raw';

import { BlogLayout } from '@/features/blog/BlogLayout';
import { blogFeedHref } from '@/features/blog/links';
import { shownLanguage } from '@/libs/i18n';

import stylesheet from '../index.css?url';

// The blog runs no JavaScript, so nothing can set the `.dark` class: the dark tokens of the shared
// file apply from the system's scheme instead.
const darkTokens = /:root:where\(\.dark\)\s*\{([^}]*)\}/.exec(tokens)?.[1];
if (darkTokens === undefined) throw new Error('tokens.css has no dark block');
const darkStyle = `@media (prefers-color-scheme: dark) { html:root { color-scheme: dark; ${darkTokens} } }`;

/** What a page says about itself to search engines and link previews. */
export interface PageHead {
  title: string;
  description?: string;
  /** The page's own full address: none on a page that says something went wrong. */
  url?: string;
  image?: string;
  kind?: 'article' | 'website';
}

/** A whole page of the blog, as a string. */
export function renderDocument(instance: i18n, head: PageHead, children: ReactNode): string {
  const page = (
    <html lang={shownLanguage(instance)}>
      <head>
        <meta charSet='utf-8' />
        <meta name='viewport' content='width=device-width, initial-scale=1.0' />
        <meta name='color-scheme' content='light dark' />
        <link rel='icon' href='/favicon.ico' sizes='32x32' />
        <link rel='icon' href='/favicon.svg' type='image/svg+xml' />
        <title>{head.title}</title>
        {head.description === undefined ? null : <meta name='description' content={head.description} />}
        {head.url === undefined ? (
          <meta name='robots' content='noindex' />
        ) : (
          <>
            <link rel='canonical' href={head.url} />
            <meta property='og:url' content={head.url} />
            <meta property='og:type' content={head.kind ?? 'website'} />
            <meta property='og:title' content={head.title} />
            {head.description === undefined ? null : <meta property='og:description' content={head.description} />}
            {head.image === undefined ? null : <meta property='og:image' content={head.image} />}
          </>
        )}
        <link rel='alternate' type='application/atom+xml' href={blogFeedHref} />
        <link rel='stylesheet' href={stylesheet} />
        <style>{darkStyle}</style>
      </head>
      <body>
        <I18nextProvider i18n={instance}>
          <BlogLayout>{children}</BlogLayout>
        </I18nextProvider>
      </body>
    </html>
  );
  return `<!DOCTYPE html>${renderToStaticMarkup(page)}`;
}
