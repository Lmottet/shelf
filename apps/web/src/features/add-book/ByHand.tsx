import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { useIntent } from './intent';

/** To the form by hand, the ISBN filled in and the page's `?as=` kept. */
export function ByHand({ isbn, label }: Readonly<{ isbn: string; label: 'byHand' | 'notThis' }>) {
  const { t } = useTranslation('addBook');
  const intent = useIntent();
  return (
    <Link
      to='/library/add/manual'
      search={{ isbn: Number(isbn), as: intent }}
      className='rounded-sm py-2 touch-link text-sm font-medium text-primary underline underline-offset-4 focus-ring'
    >
      {t(label)}
    </Link>
  );
}
