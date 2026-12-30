import type { ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import type { Poster } from '@shelf/contract/model';

import { Rating } from '@/features/library-item/Rating';

import { PostFacts, type PostFactsData } from './PostFacts';

export interface ArticlePost extends PostFactsData {
  title: string;
  poster?: Poster | null;
}

interface PostArticleProps {
  post: ArticlePost;
  /** The body, its Markdown already rendered with raw HTML off. */
  bodyHtml: string;
  /** An `h2` where the page already has its title, as beside the editor. */
  heading?: 'h1' | 'h2';
  /** What stands over the Poster. */
  children?: ReactNode;
}

/** A Post's Poster, title, facts and text, shown in its own language: the i18n instance must be in it. */
export function PostArticle({ post, bodyHtml, heading: Heading = 'h1', children }: Readonly<PostArticleProps>) {
  const { t } = useTranslation('postView');
  return (
    <article className='flex flex-col gap-6'>
      {children}
      {post.poster ? (
        // The box is kept before the image arrives, so the title doesn't jump.
        <img src={post.poster.url} alt={post.poster.alt} className='aspect-[3/2] w-full rounded-xl bg-muted object-contain' />
      ) : null}
      <header className='flex max-w-[58ch] flex-col gap-3'>
        <Heading className='font-serif text-4xl leading-[1.15] font-semibold tracking-tight wrap-anywhere'>{post.title}</Heading>
        <PostFacts post={post} isOwnPage />
        {post.rating ? (
          <p className='flex items-center gap-2 text-sm font-medium'>
            {t('verdict')}
            <Rating rating={post.rating} isTheirs />
          </p>
        ) : null}
      </header>
      {/* eslint-disable-next-line @eslint-react/dom-no-dangerously-set-innerhtml -- markdown-it with raw HTML off (ADR 0013). */}
      <div className='blog-prose max-w-[58ch]' dangerouslySetInnerHTML={{ __html: bodyHtml }} />
    </article>
  );
}
