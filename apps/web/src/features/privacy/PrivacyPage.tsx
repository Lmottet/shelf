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
      <Section title={t('google.title')}>
        <List items={[t('google.invitation'), t('google.signIn'), t('google.use'), t('google.email')]} />
      </Section>
      <Section title={t('entered.title')}>
        <List
          items={[
            t('entered.profile'),
            t('entered.books'),
            t('entered.reading'),
            t('entered.loans'),
            t('entered.meetings'),
            t('entered.discord'),
            t('entered.admins'),
          ]}
        />
      </Section>
      <Section title={t('technical.title')}>
        <List
          items={[
            t('technical.sessions'),
            t('technical.cookies'),
            t('technical.browser'),
            t('technical.ip'),
            t('technical.push'),
            t('technical.logs'),
            t('technical.errors'),
            t('technical.crashes'),
            t('technical.tracking'),
          ]}
        />
      </Section>
      <Section title={t('visibility.title')}>
        <List items={[t('visibility.members'), t('visibility.signedOut'), t('visibility.discord'), t('visibility.bot'), t('visibility.blog')]} />
      </Section>
      <Section title={t('thirdParties.title')}>
        <List
          items={[
            t('thirdParties.google'),
            t('thirdParties.openLibrary'),
            t('thirdParties.covers'),
            t('thirdParties.hosting'),
            t('thirdParties.cloudflare'),
            t('thirdParties.github'),
            t('thirdParties.anthropic'),
            t('thirdParties.sentry'),
            t('thirdParties.discord'),
            t('thirdParties.expo'),
          ]}
        />
      </Section>
      <Section title={t('retention.title')}>
        <p>{t('retention.kept')}</p>
        <p>{t('retention.request')}</p>
        <p>{t('retention.remains')}</p>
        <List items={[t('retention.books'), t('retention.invitation'), t('retention.loans'), t('retention.posted'), t('retention.backups')]} />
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

function List({ items }: Readonly<{ items: readonly string[] }>) {
  return (
    <ul className='flex list-disc flex-col gap-2 pl-5'>
      {items.map((item) => (
        <li key={item}>{item}</li>
      ))}
    </ul>
  );
}
