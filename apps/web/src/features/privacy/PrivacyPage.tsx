import type { ReactNode } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { LanguageSwitcher } from '@/components/base/LanguageSwitcher';
import { PageTitle } from '@/components/layout/PageTitle';

const contact = 'privacy@hexbound.page';

/** What Shelf stores, who sees it and where it goes. Read signed out: it asks the API for nothing. */
export function PrivacyPage() {
  const { t } = useTranslation('privacy');

  return (
    <main id='main' className='mx-auto flex w-full max-w-2xl flex-col gap-8 p-6'>
      <div className='flex items-center justify-between gap-4'>
        {/* Home, which sends a signed-out visitor to sign-in. Not preloaded: that would ask the API who they are. */}
        <Link to='/' preload={false} className='text-sm text-muted-foreground underline underline-offset-4'>
          {t('back')}
        </Link>
        <LanguageSwitcher />
      </div>
      <div className='flex flex-col gap-3'>
        <PageTitle>{t('title')}</PageTitle>
        <p className='text-sm text-muted-foreground'>{t('updated')}</p>
        <p>{t('intro')}</p>
        <p>
          {t('responsible')}{' '}
          <a className='underline underline-offset-4' href={`mailto:${contact}`}>
            {contact}
          </a>
        </p>
      </div>
      <Section title={t('data.title')}>
        <p>{t('data.list')}</p>
      </Section>
      <Section title={t('purpose.title')}>
        <p>{t('purpose.text')}</p>
      </Section>
      <Section title={t('access.title')}>
        <p>{t('access.members')}</p>
        <p>{t('access.providers')}</p>
      </Section>
      <Section title={t('retention.title')}>
        <p>{t('retention.text')}</p>
      </Section>
      <Section title={t('rights.title')}>
        <p>{t('rights.text')}</p>
      </Section>
    </main>
  );
}

function Section({ title, children }: Readonly<{ title: string; children: ReactNode }>) {
  return (
    <section className='flex flex-col gap-3'>
      <h2 className='text-lg font-semibold'>{title}</h2>
      {children}
    </section>
  );
}
