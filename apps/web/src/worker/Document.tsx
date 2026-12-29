import type { ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

import type { i18n } from 'i18next';
import { I18nextProvider } from 'react-i18next';

import type { Language } from '@shelf/contract/model';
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
  siteName?: string;
  language?: Language;
  image?: { url: string; alt: string };
  /** Given for a Post, and only for one. */
  article?: { published: string; modified: string; author: string };
  /** schema.org data, written as JSON-LD. */
  linkedData?: object;
}

const locales: Record<Language, string> = { fr: 'fr_FR', en: 'en_GB' };

/** JSON that cannot end the element holding it, whatever a title says. */
const inScript = (data: object) => JSON.stringify(data).replaceAll('<', String.raw`\u003c`);

function Preview({ head }: Readonly<{ head: PageHead }>) {
  const { article, image } = head;
  return (
    <>
      <link rel='canonical' href={head.url} />
      <meta property='og:url' content={head.url} />
      <meta property='og:type' content={article ? 'article' : 'website'} />
      <meta property='og:title' content={head.title} />
      {head.description === undefined ? null : <meta property='og:description' content={head.description} />}
      {head.siteName === undefined ? null : <meta property='og:site_name' content={head.siteName} />}
      {head.language === undefined ? null : <meta property='og:locale' content={locales[head.language]} />}
      {image ? (
        <>
          <meta property='og:image' content={image.url} />
          <meta property='og:image:alt' content={image.alt} />
          <meta name='twitter:card' content='summary_large_image' />
        </>
      ) : null}
      {article ? (
        <>
          <meta name='author' content={article.author} />
          <meta property='article:published_time' content={article.published} />
          <meta property='article:modified_time' content={article.modified} />
        </>
      ) : null}
      {/* eslint-disable-next-line @eslint-react/dom-no-dangerously-set-innerhtml -- data of ours, unable to close its element. */}
      {head.linkedData ? <script type='application/ld+json' dangerouslySetInnerHTML={{ __html: inScript(head.linkedData) }} /> : null}
    </>
  );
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
        {head.url === undefined ? <meta name='robots' content='noindex' /> : <Preview head={head} />}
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
