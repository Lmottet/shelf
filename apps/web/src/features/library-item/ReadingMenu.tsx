import { useRef, useState } from 'react';

import { BookOpen, Check, CircleStop, Ellipsis, Pause, Play } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, ProgressEntry } from '@shelf/contract/model';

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
  /** Where the page shows no Finish of its own. */
  onFinish?: () => void;
  /** Where the page shows Stop alone for this book's timer. */
  pause?: { isPaused: boolean; onToggle: () => void };
}

/** What is done less often with a book being read. */
export function ReadingMenu({ item, readingId, withProgress, isBusy, onLogged, onStop, onFinish, pause }: Readonly<ReadingMenuProps>) {
  const { t } = useTranslation('libraryItem');
  const [isLogging, setIsLogging] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const { title } = item.edition;

  return (
    <>
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <Button ref={triggerRef} variant='ghost' size='icon-sm' isTouchSized aria-label={t('actions.more', { title })}>
            <Ellipsis aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align='end'>
          {pause ? (
            <DropdownMenuItem disabled={isBusy} onSelect={pause.onToggle}>
              {pause.isPaused ? <Play aria-hidden /> : <Pause aria-hidden />}
              {t(pause.isPaused ? 'timer.resumeLong' : 'timer.pauseLong')}
            </DropdownMenuItem>
          ) : null}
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
          {onFinish ? (
            <DropdownMenuItem disabled={isBusy} onSelect={onFinish}>
              <Check aria-hidden />
              {t('actions.finish')}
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
            onSaved={(entry) => {
              setIsLogging(false);
              onLogged(entry);
            }}
          />
        </DialogContent>
      </Dialog>
    </>
  );
}
