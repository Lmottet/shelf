import { BookX } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { DropdownMenuItem } from '@/components/ui/dropdown-menu';

/** Abandons the book being read. Faded: it is not what one comes to a menu for. */
export function AbandonItem({ isBusy, onAbandon }: Readonly<{ isBusy: boolean; onAbandon: () => void }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <DropdownMenuItem className='text-muted-foreground' disabled={isBusy} onSelect={onAbandon}>
      <BookX aria-hidden />
      {t('actions.abandon')}
    </DropdownMenuItem>
  );
}
