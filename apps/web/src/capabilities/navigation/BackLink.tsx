import { Link, linkOptions } from '@tanstack/react-router';

import { ArrowLeft } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';

/** The page each detail page sits under, named as the place it leads to. */
export const parents = {
  library: { label: 'frame.places.library', link: linkOptions({ to: '/library' }) },
  group: { label: 'frame.places.group', link: linkOptions({ to: '/group' }) },
  meetings: { label: 'frame.places.meetings', link: linkOptions({ to: '/meetings' }) },
  add: { label: 'frame.add', link: linkOptions({ to: '/library/add' }) },
  adminMeetings: { label: 'frame.admin.meetings', link: linkOptions({ to: '/admin/meetings' }) },
  adminBooks: { label: 'frame.books', link: linkOptions({ to: '/admin/catalogue/books' }) },
  adminAuthors: { label: 'frame.authors', link: linkOptions({ to: '/admin/catalogue/authors' }) },
  adminSeries: { label: 'frame.series', link: linkOptions({ to: '/admin/catalogue/series' }) },
} as const;

export type Parent = keyof typeof parents;

/** Up to the parent page, however this one was arrived at. */
export function BackLink({ to }: Readonly<{ to: Parent }>) {
  const { t } = useTranslation();
  const { label, link } = parents[to];
  return (
    <Button asChild variant='ghost' size='sm' className='-ml-3 self-start max-lg:h-11'>
      <Link {...link}>
        <ArrowLeft aria-hidden />
        {t(label)}
      </Link>
    </Button>
  );
}
