import { createFileRoute } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

export const Route = createFileRoute('/')({
  component: Home,
});

// A placeholder until the Library screens exist.
function Home() {
  const { t } = useTranslation();
  return (
    <main className='mx-auto flex min-h-svh max-w-2xl flex-col gap-2 p-6'>
      <h1 className='text-2xl font-semibold'>{t('home.title')}</h1>
      <p className='text-muted-foreground'>{t('home.placeholder')}</p>
    </main>
  );
}
