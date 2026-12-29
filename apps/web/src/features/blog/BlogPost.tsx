import { useTranslation } from 'react-i18next';

import type { PublicBlogPost } from '@shelf/contract/model';

import { Rating } from '@/features/library-item/Rating';

import { blogListHref } from './links';
import { PostFacts } from './PostFacts';
import { References } from './References';

function BackToList() {
  const { t } = useTranslation('blog');
  return (
    <a href={blogListHref()} className='self-start rounded-sm py-3 text-sm font-medium text-primary underline focus-ring'>
      {t('allPosts')}
    </a>
  );
}

/**
 * One Post (docs/pages/blog-post.md), shown in its own language: the i18n instance must be in it.
 * `bodyHtml` is the body, its Markdown already rendered with raw HTML off.
 */
export function BlogPost({ post, bodyHtml }: Readonly<{ post: PublicBlogPost; bodyHtml: string }>) {
  const { t } = useTranslation('blog');
  return (
    <div className='flex flex-col gap-10'>
      <article className='flex flex-col gap-6'>
        <BackToList />
        {post.poster ? (
          // The box is kept before the image arrives, so the title doesn't jump.
          <img src={post.poster.url} alt={post.poster.alt} className='aspect-[3/2] w-full rounded-xl bg-muted object-contain' />
        ) : null}
        <header className='flex max-w-[58ch] flex-col gap-3'>
          <h1 className='text-4xl leading-[1.15] font-semibold tracking-tight wrap-anywhere'>{post.title}</h1>
          <PostFacts post={post} withUpdate />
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
      <References references={post.references} />
      <div className='flex border-t pt-3'>
        <BackToList />
      </div>
    </div>
  );
}
