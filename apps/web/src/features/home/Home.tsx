import { useTranslation } from 'react-i18next';

/** The signed-in home page; a placeholder until the Library screens exist. */
export function Home() {
  const { t } = useTranslation('home');
  return (
    <div className='flex flex-col gap-2'>
      <h1 className='text-2xl font-semibold'>{t('title')}</h1>
      <p className='text-muted-foreground'>{t('placeholder')}</p>
    </div>
  );
}
