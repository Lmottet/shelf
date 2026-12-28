import { useTranslation } from 'react-i18next';

import { WithBeside } from '@/components/beside/Beside';
import { PageTitle } from '@/components/PageTitle';

/** A book's page. */
export function BookPage() {
  const { t } = useTranslation('book');
  return (
    <WithBeside>
      <PageTitle>{t('title')}</PageTitle>
    </WithBeside>
  );
}
