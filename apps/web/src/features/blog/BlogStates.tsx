import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';

import { blogListHref } from './links';

/** No such Post, or an address that can't be read. It leads to the list, not Home. */
export function BlogNotFound() {
  const { t } = useTranslation('blog');
  return (
    <div className='flex flex-col items-center gap-4 py-10 text-center'>
      <h1 className='text-2xl font-semibold'>{t('notFound.title')}</h1>
      <p className='text-muted-foreground'>{t('notFound.description')}</p>
      <Button asChild className='max-sm:h-11'>
        <a href={blogListHref()}>{t('allPosts')}</a>
      </Button>
    </div>
  );
}

/** The API did not answer. "Try again" is a link to this same address: nothing retries by itself. */
export function BlogLoadFailure({ href }: Readonly<{ href: string }>) {
  const { t } = useTranslation('blog');
  return (
    <div className='flex flex-col items-center gap-4 py-10 text-center'>
      <h1 className='text-2xl font-semibold'>{t('loadFailed')}</h1>
      <Button asChild className='max-sm:h-11'>
        <a href={href}>{t('retry')}</a>
      </Button>
    </div>
  );
}
