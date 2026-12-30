import { useTranslation } from 'react-i18next';

/** The sort in words on a phone, where its button is an icon. Readers hear it on the button. */
export function SortLine({ sort }: Readonly<{ sort: string }>) {
  const { t } = useTranslation('library');
  return (
    <p aria-hidden className='text-sm text-muted-foreground sm:hidden'>
      {t('toolbar.sort')} {sort}
    </p>
  );
}
