import { linkOptions } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { SectionWithTabs } from '@/components/layout/SectionWithTabs';

const tabs = [
  // Exact: every other tab's address starts with this one.
  { label: 'guilds', link: linkOptions({ to: '/admin/discord', activeOptions: { exact: true } }) },
  { label: 'songs.title', link: linkOptions({ to: '/admin/discord/songs' }) },
  { label: 'triggers.title', link: linkOptions({ to: '/admin/discord/triggers' }) },
  { label: 'randomReplies.title', link: linkOptions({ to: '/admin/discord/random-replies' }) },
  { label: 'commandReplies.title', link: linkOptions({ to: '/admin/discord/command-replies' }) },
  { label: 'birthdays.title', link: linkOptions({ to: '/admin/discord/birthdays' }) },
] as const;

/** The Discord section of the Admin area: its title and tabs around each of its pages. */
export function DiscordLayout() {
  const { t } = useTranslation('discord');
  return <SectionWithTabs title={t('title')} navLabel={t('nav')} tabs={tabs.map(({ label, link }) => ({ label: t(label), link }))} />;
}
