import type { Ref } from 'react';

import { useTranslation } from 'react-i18next';

import { EmptyState } from '@/components/feedback/EmptyState';
import { Button } from '@/components/ui/button';

import { refocusSearch } from './Toolbar';

/** What the search and filters leave nothing of, and the way back. */
export function NoMatch({ ref, clear, onClear }: Readonly<{ ref?: Ref<HTMLButtonElement>; clear: string; onClear: () => void }>) {
  const { t } = useTranslation('library');
  return (
    <EmptyState message={t('noMatch')}>
      <Button
        ref={ref}
        variant='outline'
        className='max-sm:h-11'
        onClick={(event) => {
          refocusSearch(event);
          onClear();
        }}
      >
        {clear}
      </Button>
    </EmptyState>
  );
}
