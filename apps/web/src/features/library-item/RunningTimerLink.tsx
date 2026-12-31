import { Link } from '@tanstack/react-router';

import { Timer } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { useRunningSitting } from '@/domain/library-item/sittings';

/** In the header while a timer runs or is paused: the way back to its book, from any page. */
export function RunningTimerLink() {
  const { t } = useTranslation('libraryItem');
  const sitting = useRunningSitting().data?.sitting;
  if (!sitting) return null;
  const label = t(sitting.paused_at ? 'timer.headerPaused' : 'timer.headerRunning', { title: sitting.title });
  return (
    <Link
      to='/books/$editionId'
      params={{ editionId: sitting.edition_id }}
      aria-label={label}
      title={label}
      className={`flex size-11 shrink-0 items-center justify-center rounded-lg focus-ring ${sitting.paused_at ? 'text-muted-foreground' : 'bg-primary-soft text-primary'}`}
    >
      <Timer aria-hidden className='size-5' />
    </Link>
  );
}
