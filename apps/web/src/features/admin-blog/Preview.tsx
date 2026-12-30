import { useDeferredValue, useMemo, type MouseEvent } from 'react';

import { I18nextProvider, useTranslation } from 'react-i18next';

import type { AdminBlogPost } from '@shelf/contract/model';

import { PostArticle } from '@/features/post-view/PostArticle';
import { References } from '@/features/post-view/References';
import { createStaticI18n } from '@/libs/i18n';
import { renderMarkdown } from '@/utils/markdown';

import { cardOf, type PostValues } from './post-values';

/** A link followed in the preview must not take the editor's place. */
function openApart(event: MouseEvent) {
  const anchor = event.target instanceof Element ? event.target.closest('a') : null;
  if (!anchor) return;
  event.preventDefault();
  window.open(anchor.href, '_blank', 'noopener');
}

/** The Post as its public page would show what is typed, in the Post's own language. */
export function Preview({ post, values, className }: Readonly<{ post: AdminBlogPost; values: PostValues; className?: string }>) {
  const { t } = useTranslation('adminBlog');
  const { language, posterId } = values;
  // Typing comes first: a long text is rendered when the browser has a moment.
  const body = useDeferredValue(values.body);
  const bodyHtml = useMemo(() => renderMarkdown(body), [body]);
  const i18n = useMemo(() => createStaticI18n(language), [language]);
  const url = post.images.find((one) => one.image_id === posterId)?.url;
  const shown = {
    title: values.title,
    author_name: post.author_name,
    published_at: post.published_at,
    updated_at: post.updated_at,
    rating: values.rating,
    poster: url ? { url, alt: values.posterAlt } : null,
  };
  return (
    <section aria-label={t('view.preview')} className={className}>
      <I18nextProvider i18n={i18n}>
        <div lang={language} className='flex flex-col gap-10' onClick={openApart}>
          <PostArticle post={shown} bodyHtml={bodyHtml} heading='h2' />
          <References references={values.references.map((reference) => cardOf(reference))} />
        </div>
      </I18nextProvider>
    </section>
  );
}
