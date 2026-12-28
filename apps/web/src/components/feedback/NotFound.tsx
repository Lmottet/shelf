import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { useDocumentTitle } from '@/components/layout/use-document-title';
import { Button } from '@/components/ui/button';

/** Any path no route matches: in the signed-in frame's page area, or in a `CenteredPage` (see routes/__root.tsx). */
export function NotFound() {
  const { t } = useTranslation();
  useDocumentTitle(t('notFound.title'));
  return (
    <div className='flex flex-col items-center gap-4 text-center'>
      <h1 className='text-2xl font-semibold'>{t('notFound.title')}</h1>
      <p className='text-muted-foreground'>{t('notFound.description')}</p>
      <Button asChild>
        <Link to='/'>{t('notFound.backHome')}</Link>
      </Button>
    </div>
  );
}
