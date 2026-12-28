import { Star } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { cn } from '@/utils/cn';

const stars = [1, 2, 3, 4, 5] as const;

function StarShape({ filled }: Readonly<{ filled: boolean }>) {
  return <Star aria-hidden className={cn('text-primary size-3.5', filled && 'fill-current')} />;
}

/** Your rating, as read. */
export function Rating({ rating }: Readonly<{ rating: number }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <span role='img' aria-label={t('entry.rated', { rating })} className='inline-flex'>
      {stars.map((star) => (
        <StarShape key={star} filled={star <= rating} />
      ))}
    </span>
  );
}

/** Your rating, to give or change in one press. */
export function RatingInput({ title, rating, onRate }: Readonly<{ title: string; rating: number; onRate: (rating: number) => void }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <div role='group' aria-label={t('actions.rate', { title })} className='-ml-1 flex'>
      {stars.map((star) => (
        <button
          key={star}
          type='button'
          aria-label={t('actions.stars', { count: star })}
          aria-pressed={star === rating}
          onClick={() => {
            onRate(star);
          }}
          className='focus-visible:ring-ring flex size-7 cursor-pointer items-center justify-center rounded-sm outline-none focus-visible:ring-2 [&_svg]:size-5'
        >
          <StarShape filled={star <= rating} />
        </button>
      ))}
    </div>
  );
}
