import { useTranslation } from 'react-i18next';

import type { PublicBlogPost } from '@shelf/contract/model';

import { PostArticle } from '@/features/post-view/PostArticle';
import { References } from '@/features/post-view/References';

import { blogListHref } from './links';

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
  return (
    <div className='flex flex-col gap-10'>
      <PostArticle post={post} bodyHtml={bodyHtml}>
        <BackToList />
      </PostArticle>
      <References references={post.references} />
      <div className='flex border-t pt-3'>
        <BackToList />
      </div>
    </div>
  );
}
