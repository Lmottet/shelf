import { useId } from 'react';

import { Link, useRouteContext } from '@tanstack/react-router';

import { ShieldCheck } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { isAdmin } from '@shelf/shared';

import { Button } from '@/components/ui/button';

/** The way into Admin mode, for Admins only. */
export function AdminModeSection() {
  const { t } = useTranslation('profile');
  const headingId = useId();
  const { me } = useRouteContext({ from: '/_authenticated' });
  if (!isAdmin(me)) return null;

  return (
    <section aria-labelledby={headingId} className='flex flex-col items-start gap-3'>
      <h2 id={headingId} className='font-serif text-2xl font-semibold tracking-tight'>
        {t('admin')}
      </h2>
      <Button variant='outline' className='max-sm:h-11' asChild>
        <Link to='/admin'>
          <ShieldCheck aria-hidden />
          {t('adminMode')}
        </Link>
      </Button>
    </section>
  );
}
