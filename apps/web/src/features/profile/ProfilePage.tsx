import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { PageTitle } from '@/components/layout/PageTitle';

import { AdminModeSection } from './AdminModeSection';
import { DiscordSection } from './DiscordSection';
import { LanguageSection } from './LanguageSection';
import { NameSection } from './NameSection';
import { SessionsSection } from './SessionsSection';

export function ProfilePage() {
  const { t } = useTranslation('profile');
  return (
    <div className='flex max-w-xl flex-col gap-6'>
      <PageTitle>{t('title')}</PageTitle>
      {/* A rule between sections; a section that shows nothing leaves none. */}
      <div className='flex flex-col divide-y *:py-6 *:first:pt-0 *:last:pb-0'>
        <NameSection />
        <LanguageSection />
        <AdminModeSection />
        <SessionsSection />
        <DiscordSection />
        <div>
          <Link to='/privacy' className='touch-link text-sm text-muted-foreground underline underline-offset-4'>
            {t('privacy')}
          </Link>
        </div>
      </div>
    </div>
  );
}
