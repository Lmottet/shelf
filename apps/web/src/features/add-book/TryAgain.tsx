import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';

export function TryAgain({ onClick }: Readonly<{ onClick: () => void }>) {
  const { t } = useTranslation('addBook');
  return (
    <Button variant='outline' isTouchSized onClick={onClick}>
      {t('retry')}
    </Button>
  );
}
