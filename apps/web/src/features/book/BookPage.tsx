import { useTranslation } from 'react-i18next';

import { WithBeside } from '@/capabilities/navigation/beside/Beside';
import { PageTitle } from '@/components/layout/PageTitle';

/** A book's page. */
export function BookPage() {
  const { t } = useTranslation('book');
  return (
    <WithBeside>
      <PageTitle>{t('title')}</PageTitle>
    </WithBeside>
  );
}
