import { useTranslation } from 'react-i18next';

import { useDocumentTitle } from '@/components/layout/use-document-title';

import { AdminModeSection } from './AdminModeSection';
import { DiscordSection } from './DiscordSection';
import { LanguageSection } from './LanguageSection';

export function ProfilePage() {
  const { t } = useTranslation('profile');
  useDocumentTitle(t('title'));
  return (
    <div className='flex max-w-md flex-col gap-6'>
      <h1 className='text-2xl font-semibold'>{t('title')}</h1>
      <LanguageSection />
      <AdminModeSection />
      <DiscordSection />
    </div>
  );
}
