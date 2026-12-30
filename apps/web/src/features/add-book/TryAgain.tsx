import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';

export function TryAgain({ onClick }: Readonly<{ onClick: () => void }>) {
  const { t } = useTranslation('addBook');
  return (
    <Button variant='outline' className='max-sm:h-11' onClick={onClick}>
      {t('retry')}
    </Button>
  );
}
