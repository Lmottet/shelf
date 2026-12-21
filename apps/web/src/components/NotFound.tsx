import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';

/** Any path no route matches. */
export function NotFound() {
  const { t } = useTranslation();
  return (
    <main className='mx-auto flex min-h-svh max-w-md flex-col items-center justify-center gap-4 p-6 text-center'>
      <h1 className='text-2xl font-semibold'>{t('notFound.title')}</h1>
      <p className='text-muted-foreground'>{t('notFound.description')}</p>
      <Button asChild>
        <Link to='/'>{t('notFound.backHome')}</Link>
      </Button>
    </main>
  );
}
