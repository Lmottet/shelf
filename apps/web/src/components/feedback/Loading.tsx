import { LoaderCircle } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { cn } from '@/utils/cn';

/** Something being read: a spinner, with its words for screen readers alone. */
export function Loading({ className }: Readonly<{ className?: string }>) {
  const { t } = useTranslation();
  return (
    <div role='status' className={cn('flex items-center justify-center py-4 text-muted-foreground', className)}>
      <LoaderCircle aria-hidden className='size-5 animate-spin motion-reduce:animate-none' />
      <span className='sr-only'>{t('loading')}</span>
    </div>
  );
}
