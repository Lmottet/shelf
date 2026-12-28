import type { ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import { LanguageSwitcher } from '@/components/LanguageSwitcher';
import { PageTitle } from '@/components/PageTitle';

const contact = 'privacy@hexbound.page';

/** What Shelf stores, who sees it and where it goes. Read signed out: it asks the API for nothing. */
export function PrivacyPage() {
  const { t } = useTranslation('privacy');

  return (
    <main id='main' className='mx-auto flex w-full max-w-2xl flex-col gap-8 p-6'>
      <div className='flex justify-end'>
        <LanguageSwitcher />
      </div>
      <div className='flex flex-col gap-3'>
        <PageTitle>{t('title')}</PageTitle>
        <p className='text-muted-foreground text-sm'>{t('updated')}</p>
        <p>{t('intro')}</p>
        <p>
          {t('responsible')}{' '}
          <a className='underline underline-offset-4' href={`mailto:${contact}`}>
            {contact}
          </a>
        </p>
      </div>
      <Section title={t('stored.title')}>
        <p>{t('stored.account')}</p>
        <p>{t('stored.reading')}</p>
        <p>{t('stored.others')}</p>
      </Section>
      <Section title={t('technical.title')}>
        <p>{t('technical.signIn')}</p>
        <p>{t('technical.logs')}</p>
        <p>{t('technical.errors')}</p>
      </Section>
      <Section title={t('visibility.title')}>
        <p>{t('visibility.members')}</p>
        <p>{t('visibility.discord')}</p>
      </Section>
      <Section title={t('services.title')}>
        <p>{t('services.hosting')}</p>
        <p>{t('services.books')}</p>
        <p>{t('services.others')}</p>
      </Section>
      <Section title={t('retention.title')}>
        <p>{t('retention.kept')}</p>
        <p>{t('retention.deletion')}</p>
        <p>{t('retention.remains')}</p>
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
