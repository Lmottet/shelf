import type { ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import { Rating } from '@/features/library-item/Rating';
import { useLanguage } from '@/libs/i18n';
import { formatInstantDay } from '@/utils/format';

/** What the facts of a Post are read from: a draft has no date, and its author may have no name yet. */
export interface PostFactsData {
  author_name?: string | null;
  published_at?: string | null;
  updated_at?: string | null;
  rating?: number | null;
}

/** Who wrote a Post and when. In the list its stars come with these; a Post's own page names them its verdict. */
export function PostFacts({ post, isOwnPage = false, children }: Readonly<{ post: PostFactsData; isOwnPage?: boolean; children?: ReactNode }>) {
  const { t } = useTranslation('postView');
  const language = useLanguage();
  return (
    <div className='tabular flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-muted-foreground'>
      {post.author_name ? <span className='wrap-anywhere'>{t('by', { name: post.author_name })}</span> : null}
      {post.published_at ? <time dateTime={post.published_at}>{formatInstantDay(post.published_at, language)}</time> : null}
      {isOwnPage && post.updated_at ? <span>{t('updated', { date: formatInstantDay(post.updated_at, language) })}</span> : null}
      {!isOwnPage && post.rating ? <Rating rating={post.rating} isTheirs /> : null}
      {children}
    </div>
  );
}
