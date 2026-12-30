import { useTranslation } from 'react-i18next';

import { Loading } from '@/components/feedback/Loading';
import { useIsOnline } from '@/hooks/use-is-online';

/** A scanned book not looked up yet: on its way, or waiting for signal. */
export function AwaitedBook() {
  const { t } = useTranslation('addBook');
  const isOnline = useIsOnline();
  if (isOnline) return <Loading />;
  return (
    <p role='status' className='text-sm'>
      {t('scan.offline')}
    </p>
  );
}
