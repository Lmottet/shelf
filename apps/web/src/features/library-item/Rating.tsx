import { Star } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { cn } from '@/utils/cn';

const stars = [1, 2, 3, 4, 5] as const;

function StarShape({ filled }: Readonly<{ filled: boolean }>) {
  return <Star aria-hidden className={cn('size-3.5 text-primary', filled && 'fill-current')} />;
}

/** A rating, as read: yours, or a member's. */
export function Rating({ rating, isTheirs = false }: Readonly<{ rating: number; isTheirs?: boolean }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <span role='img' aria-label={t(isTheirs ? 'entry.theirRating' : 'entry.rated', { rating })} className='inline-flex'>
      {stars.map((star) => (
        <StarShape key={star} filled={star <= rating} />
      ))}
    </span>
  );
}

/** Your rating, to give or change in one press. */
export function RatingInput({
  title,
  label,
  rating,
  onRate,
}: Readonly<{ title: string; label?: string; rating: number; onRate: (rating: number) => void }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <div
      role='group'
      aria-label={label ?? t('actions.rate', { title })}
      className='-ml-1 grid grid-cols-[repeat(5,minmax(0,1.75rem))] max-sm:grid-cols-[repeat(5,minmax(0,2.75rem))]'
    >
      {stars.map((star) => (
        <button
          key={star}
          type='button'
          aria-label={t('actions.stars', { count: star })}
          aria-pressed={star === rating}
          onClick={() => {
            onRate(star);
          }}
          className='flex h-7 cursor-pointer items-center justify-center rounded-sm focus-ring pointer-coarse:h-11 [&_svg]:size-5'
        >
          <StarShape filled={star <= rating} />
        </button>
      ))}
    </div>
  );
}
