import { useTranslation } from 'react-i18next';

import type { BlogPostSummary, Language } from '@shelf/contract/model';
import { languages } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { PostFacts } from '@/features/post-view/PostFacts';

import { blogFeedHref, blogListHref, blogPostHref } from './links';

/** All, or one language: plain links, the current one underlined. */
function Languages({ picked }: Readonly<{ picked: Language | undefined }>) {
  const { t } = useTranslation(['blog', 'app']);
  const options = [undefined, ...languages] as const;
  return (
    <nav aria-label={t('languages')} className='flex flex-wrap gap-x-5 border-b'>
      {options.map((code) => (
        <a
          key={code ?? 'all'}
          href={blogListHref(code)}
          lang={code}
          aria-current={code === picked ? 'page' : undefined}
          className='-mb-px border-b-2 border-transparent py-2 text-sm font-medium text-muted-foreground focus-ring hover:text-foreground aria-[current=page]:border-primary aria-[current=page]:text-foreground max-sm:py-3'
        >
          {code ? t(`app:language.names.${code}`) : t('all')}
        </a>
      ))}
    </nav>
  );
}

function Entry({ post }: Readonly<{ post: BlogPostSummary }>) {
  const { t } = useTranslation(['blog', 'app']);
  return (
    <li className='flex flex-col gap-4 py-8 sm:flex-row-reverse sm:items-start sm:gap-6'>
      {post.poster ? (
        // The title is the link to announce; the Poster is the same one for a pointer or a thumb.
        <a href={blogPostHref(post.slug)} tabIndex={-1} aria-hidden className='shrink-0 sm:w-52'>
          <img src={post.poster.url} alt='' loading='lazy' className='aspect-[3/2] w-full rounded-lg bg-muted object-cover' />
        </a>
      ) : null}
      <div className='flex min-w-0 flex-1 flex-col gap-2'>
        <h2 lang={post.language} className='font-serif text-2xl leading-tight font-semibold tracking-tight wrap-anywhere'>
          <a href={blogPostHref(post.slug)} className='rounded-sm focus-ring hover:underline'>
            {post.title}
          </a>
        </h2>
        <p lang={post.language} className='line-clamp-4 max-w-[58ch] leading-relaxed wrap-anywhere'>
          {post.excerpt}
        </p>
        <PostFacts post={post}>
          <span lang={post.language}>{t(`app:language.names.${post.language}`)}</span>
        </PostFacts>
      </div>
    </li>
  );
}

/** The published Posts, a page at a time (docs/pages/blog.md). */
export function BlogList({
  posts,
  picked,
  nextCursor,
  isOlder = false,
}: Readonly<{ posts: readonly BlogPostSummary[]; picked?: Language; nextCursor?: string | null; isOlder?: boolean }>) {
  const { t } = useTranslation('blog');
  // Nothing at all to filter: the line says it, without the language links.
  const isEmptyBlog = posts.length === 0 && !picked && !isOlder;
  return (
    <div className='flex flex-col gap-5'>
      <h1 className='text-4xl leading-[1.15] font-semibold tracking-tight'>{t('title')}</h1>
      {isEmptyBlog ? <p className='text-muted-foreground'>{t('nothing')}</p> : <Languages picked={picked} />}
      {picked && !isOlder && posts.length === 0 ? (
        <p className='flex flex-wrap items-center gap-x-3 gap-y-1'>
          <span className='text-muted-foreground'>{t(`nothingInLanguage.${picked}`)}</span>
          <a href={blogListHref()} className='rounded-sm py-2 font-medium text-primary underline focus-ring'>
            {t('allPosts')}
          </a>
        </p>
      ) : null}
      {/* A page past the last Post: the ones it listed have since been unpublished. */}
      {isOlder && posts.length === 0 ? (
        <a href={blogListHref(picked)} className='self-start rounded-sm py-2 font-medium text-primary underline focus-ring'>
          {t('allPosts')}
        </a>
      ) : null}
      {posts.length > 0 ? (
        <ul className='-mt-5 divide-y'>
          {posts.map((post) => (
            <Entry key={post.slug} post={post} />
          ))}
        </ul>
      ) : null}
      {isEmptyBlog ? null : (
        <div className='flex flex-wrap items-center justify-between gap-4 border-t pt-5'>
          {nextCursor ? (
            <Button asChild variant='outline' className='max-sm:h-11'>
              <a href={blogListHref(picked, nextCursor)}>{t('older')}</a>
            </Button>
          ) : (
            <span />
          )}
          <a
            href={blogFeedHref}
            className='rounded-sm py-3 text-sm font-medium text-muted-foreground focus-ring hover:text-foreground hover:underline'
          >
            {t('feed')}
          </a>
        </div>
      )}
    </div>
  );
}
