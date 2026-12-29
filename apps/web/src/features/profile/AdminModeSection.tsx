import { Link, useRouteContext } from '@tanstack/react-router';

import { ShieldCheck } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { isAdmin } from '@shelf/shared';

import { Button } from '@/components/ui/button';

/** The way into Admin mode, for Admins only. */
export function AdminModeSection() {
  const { t } = useTranslation('profile');
  const { me } = useRouteContext({ from: '/_authenticated' });
  if (!isAdmin(me)) return null;

  return (
    <div>
      <Button variant='outline' asChild>
        <Link to='/admin'>
          <ShieldCheck aria-hidden />
          {t('adminMode')}
        </Link>
      </Button>
    </div>
  );
}
