import type { ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import type { BlogPostSummary } from '@shelf/contract/model';

import { Rating } from '@/features/library-item/Rating';
import { useLanguage } from '@/libs/i18n';
import { formatInstantDay } from '@/utils/format';

/** Who wrote a Post and when. In the list its stars come with these; a Post's own page names them its verdict. */
export function PostFacts({ post, withUpdate = false, children }: Readonly<{ post: BlogPostSummary; withUpdate?: boolean; children?: ReactNode }>) {
  const { t } = useTranslation('blog');
  const language = useLanguage();
  return (
    <div className='tabular flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-muted-foreground'>
      <span className='wrap-anywhere'>{t('by', { name: post.author_name })}</span>
      <time dateTime={post.published_at}>{formatInstantDay(post.published_at, language)}</time>
      {withUpdate && post.updated_at ? <span>{t('updated', { date: formatInstantDay(post.updated_at, language) })}</span> : null}
      {!withUpdate && post.rating ? <Rating rating={post.rating} isTheirs /> : null}
      {children}
    </div>
  );
}
