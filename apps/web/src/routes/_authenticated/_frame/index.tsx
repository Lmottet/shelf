import { createFileRoute } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

export const Route = createFileRoute('/_authenticated/_frame/')({
  component: Home,
});

// A placeholder until the Library screens exist.
function Home() {
  const { t } = useTranslation();
  return (
    <div className='flex flex-col gap-2'>
      <h1 className='text-2xl font-semibold'>{t('home.title')}</h1>
      <p className='text-muted-foreground'>{t('home.placeholder')}</p>
    </div>
  );
}
