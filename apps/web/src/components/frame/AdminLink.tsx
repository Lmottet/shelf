import { Link, useRouteContext } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { isAdmin } from '@shelf/shared';

import { Button } from '@/components/ui/button';

/** The link to the Admin area, for Admins only. The Admin route turns everyone else away too. */
export function AdminLink() {
  const { t } = useTranslation();
  const { me } = useRouteContext({ from: '/_authenticated' });
  if (!isAdmin(me)) return null;

  return (
    <Button variant='ghost' asChild>
      <Link to='/admin'>{t('admin.link')}</Link>
    </Button>
  );
}
