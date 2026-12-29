// The blog's parts on their own. The pages the Worker makes of them: worker/index.test.ts.
import type { ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';

import { render, screen, within } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it } from 'vitest';

import type { PublicBlogPost } from '@shelf/contract/model';

import { createI18n } from '@/libs/i18n';

import { BlogLayout } from './BlogLayout';
import { BlogList } from './BlogList';
import { BlogPost } from './BlogPost';
import { BlogLoadFailure, BlogNotFound } from './BlogStates';

import '@/components/i18n';
import '@/features/library-item/i18n';
import './i18n';

const post: PublicBlogPost = {
  slug: 'winter-reading',
  title: 'Winter reading',
  excerpt: 'Three books for long evenings.',
  language: 'en',
  author_name: 'Ada',
  published_at: '2026-12-01T23:30:00Z',
  updated_at: '2026-12-05T10:00:00Z',
  rating: 4,
  poster: { url: 'https://images.test/poster.jpg', alt: 'A lamp beside a stack of books' },
  body: '',
  references: [
    {
      kind: 'edition',
      edition: {
        id: '0198a000-0000-7000-8000-000000000001',
        title: 'The Long Night',
        authors: [{ id: 'a1', name: 'Nora Vale' }],
        series: [{ series_id: 's1', name: 'Northern Lights', position: 1.5 }],
        format: 'physical',
        source: 'manual',
        is_manual: true,
        admin_locked: false,
        publication_year: 2019,
        cover_url: 'https://images.test/cover.jpg',
      },
    },
    { kind: 'series', series: { id: 's1', name: 'Northern Lights' } },
    { kind: 'author', author: { id: 'a1', name: 'Nora Vale' } },
  ],
};

function inEnglish(children: ReactNode) {
  const i18n = createI18n();
  void i18n.changeLanguage('en');
  return <I18nextProvider i18n={i18n}>{children}</I18nextProvider>;
}

const show = (children: ReactNode) => render(inEnglish(children));
const href = (name: string) => screen.getByRole('link', { name }).getAttribute('href');

describe('the blog’s header', () => {
  it('names the blog and leads to sign-in', () => {
    show(<BlogLayout>text</BlogLayout>);
    expect(href('Hexbound')).toBe('/blog');
    expect(href('Sign in')).toBe('/login');
  });
});

describe('the list', () => {
  it('shows each Post with its facts, in its own language', () => {
    show(<BlogList posts={[post]} />);
    expect(href('Winter reading')).toBe('/blog/winter-reading');
    expect(screen.getByRole('heading', { name: 'Winter reading' })).toHaveAttribute('lang', 'en');
    expect(screen.getByText('By Ada')).toBeInTheDocument();
    // The day in the club's time, where 23:30 UTC is the next day.
    expect(screen.getByText('December 2, 2026')).toBeInTheDocument();
    expect(screen.getByRole('img', { name: 'Their rating: 4 out of 5' })).toBeInTheDocument();
  });

  it('keeps the language in every link', () => {
    show(<BlogList posts={[post]} picked='en' nextCursor='abc' />);
    expect(screen.getByRole('link', { name: 'English' })).toHaveAttribute('aria-current', 'page');
    expect(href('Français')).toBe('/blog?language=fr');
    expect(href('All')).toBe('/blog');
    expect(href('Older posts')).toBe('/blog?language=en&cursor=abc');
    expect(href('Atom feed')).toBe('/blog/feed.xml');
  });

  it('says so in one line when nothing is published', () => {
    show(<BlogList posts={[]} />);
    expect(screen.getByText('Nothing published yet.')).toBeInTheDocument();
    expect(screen.queryByRole('link')).not.toBeInTheDocument();
  });

  it('leads back to all Posts from an older page that has emptied', () => {
    show(<BlogList posts={[]} isOlder />);
    expect(screen.queryByText('Nothing published yet.')).not.toBeInTheDocument();
    expect(href('All posts')).toBe('/blog');
    expect(href('Atom feed')).toBe('/blog/feed.xml');
  });

  it('leads back to all Posts when a language has none', () => {
    show(<BlogList posts={[]} picked='fr' />);
    expect(screen.getByText('No post in French.')).toBeInTheDocument();
    expect(href('All posts')).toBe('/blog');
  });
});

describe('a Post', () => {
  it('shows the Poster, the text and what it points to, without linking the cards', () => {
    show(<BlogPost post={post} bodyHtml='<p>The text.</p>' />);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Winter reading');
    expect(screen.getByRole('img', { name: 'A lamp beside a stack of books' })).toBeInTheDocument();
    expect(screen.getByText('Updated December 5, 2026')).toBeInTheDocument();
    expect(screen.getByText('Verdict')).toContainElement(screen.getByRole('img', { name: 'Their rating: 4 out of 5' }));
    expect(screen.getByText('The text.')).toBeInTheDocument();
    const mentioned = screen.getByRole('region', { name: 'Mentioned in this post' });
    expect(within(mentioned).getByText('Northern Lights, 1.5')).toBeInTheDocument();
    expect(within(mentioned).getByText('2019')).toBeInTheDocument();
    expect(within(mentioned).queryByRole('link')).not.toBeInTheDocument();
  });

  it('shows a cover without any JavaScript', () => {
    const page = document.createElement('div');
    page.innerHTML = renderToStaticMarkup(inEnglish(<BlogPost post={post} bodyHtml='<p>The text.</p>' />));
    document.body.append(page);
    const cover = page.querySelector('img[src="https://images.test/cover.jpg"]');
    expect(cover).not.toHaveClass('opacity-0');
    // The title is said by the placeholder under it, which a broken image leaves showing.
    expect(cover).toHaveAttribute('alt', '');
    expect(within(page).getByRole('img', { name: 'The Long Night' })).toBeInTheDocument();
    page.remove();
  });
});

describe('the states that replace a page', () => {
  it('leads to the list from an address that names nothing', () => {
    show(<BlogNotFound />);
    expect(href('All posts')).toBe('/blog');
  });

  it('reloads the same page on "Try again"', () => {
    show(<BlogLoadFailure href='/blog?language=en' />);
    expect(href('Try again')).toBe('/blog?language=en');
  });
});
