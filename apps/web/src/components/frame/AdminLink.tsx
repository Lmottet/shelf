import { Link, useRouteContext } from '@tanstack/react-router';

import { ShieldCheck } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { isAdmin } from '@shelf/shared';

import { Button } from '@/components/ui/button';

/** The link to the Admin area, for Admins only. The Admin route turns everyone else away too. */
export function AdminLink() {
  const { t } = useTranslation('admin');
  const { me } = useRouteContext({ from: '/_authenticated' });
  if (!isAdmin(me)) return null;

  return (
    <Button variant='ghost' className='max-sm:px-2' asChild>
      <Link to='/admin'>
        <ShieldCheck aria-hidden />
        {/* Icon only on a phone, where the header is narrow; the label stays the link's name. */}
        <span className='max-sm:sr-only'>{t('link')}</span>
      </Link>
    </Button>
  );
}
