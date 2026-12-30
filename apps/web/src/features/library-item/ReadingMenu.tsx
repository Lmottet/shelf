import { useCallback, useRef, useState } from 'react';

import { BookOpen, CircleStop, Ellipsis } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, ProgressEntry } from '@shelf/contract/model';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';

import { ProgressForm } from './ProgressForm';

interface ReadingMenuProps {
  item: OwnLibraryItem;
  readingId: string;
  /** Not where the progress field already shows. */
  withProgress: boolean;
  isBusy: boolean;
  onLogged: (entry: ProgressEntry) => void;
  onStop: () => void;
}

/** What is done less often with a book being read: say where you are, or stop. */
export function ReadingMenu({ item, readingId, withProgress, isBusy, onLogged, onStop }: Readonly<ReadingMenuProps>) {
  const { t } = useTranslation('libraryItem');
  const [isLogging, setIsLogging] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const dirtyRef = useRef(false);
  const onDirty = useCallback((isDirty: boolean) => {
    dirtyRef.current = isDirty;
  }, []);
  const { title } = item.edition;

  return (
    <>
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <Button ref={triggerRef} variant='ghost' size='icon-sm' className='max-sm:size-11' aria-label={t('actions.more', { title })}>
            <Ellipsis aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align='start'>
          {withProgress ? (
            <DropdownMenuItem
              onSelect={() => {
                setIsLogging(true);
              }}
            >
              <BookOpen aria-hidden />
              {t('actions.logProgress')}
            </DropdownMenuItem>
          ) : null}
          <DropdownMenuItem disabled={isBusy} onSelect={onStop}>
            <CircleStop aria-hidden />
            {t('actions.stop')}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <Dialog open={isLogging} onOpenChange={setIsLogging}>
        <DialogContent
          onCloseAutoFocus={(event) => {
            // The menu item that opened it is gone.
            event.preventDefault();
            triggerRef.current?.focus();
          }}
        >
          <DialogHeader>
            <DialogTitle>{t('actions.logProgress')}</DialogTitle>
            <DialogDescription>{title}</DialogDescription>
          </DialogHeader>
          <ProgressForm
            item={item}
            readingId={readingId}
            onDirty={onDirty}
            onSaved={(entry) => {
              setIsLogging(false);
              onLogged(entry);
            }}
          />
          <UnsavedChangesGuard unsaved={() => dirtyRef.current} />
        </DialogContent>
      </Dialog>
    </>
  );
}
