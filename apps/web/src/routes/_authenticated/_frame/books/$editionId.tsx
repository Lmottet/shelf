import { createFileRoute, useRouter } from '@tanstack/react-router';

import { ArrowLeft, Maximize2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { PageTitle } from '@/components/PageTitle';
import { Button } from '@/components/ui/button';
import { useBeside } from '@/features/library/Beside';
import { BesideList } from '@/features/library/BesideList';

export const Route = createFileRoute('/_authenticated/_frame/books/$editionId')({
  component: Page,
});

/** A book: alone, or, opened from a list, with that list beside it from 1024 px. */
function Page() {
  const { t } = useTranslation(['book', 'library']);
  const router = useRouter();
  const { editionId } = Route.useParams();
  const { beside } = useBeside();

  if (!beside) return <PageTitle>{t('title')}</PageTitle>;
  return (
    <div className='grid gap-8 lg:grid-cols-[18rem_minmax(0,1fr)]'>
      <BesideList beside={beside} editionId={editionId} />
      <div className='flex flex-col items-start gap-4'>
        <Button
          variant='outline'
          size='sm'
          onClick={() => {
            router.history.back();
          }}
        >
          <ArrowLeft aria-hidden className='lg:hidden' />
          <Maximize2 aria-hidden className='max-lg:hidden' />
          <span className='lg:hidden'>{t('library:beside.back')}</span>
          <span className='max-lg:hidden'>{t('library:beside.fullView')}</span>
        </Button>
        <PageTitle>{t('title')}</PageTitle>
      </div>
    </div>
  );
}
