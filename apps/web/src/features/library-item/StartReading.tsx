import { useRef, useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { LengthChange, OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { Dialog, DialogTrigger } from '@/components/ui/dialog';
import { isLengthUnknown } from '@/domain/library-item/length';
import { useStartReading } from '@/domain/library-item/queries';

import { LengthDialog } from './LengthDialog';
import type { ActingPage } from './page';

/** Start, or `again` once finished or stopped, in one press or through the dialog that asks for an unknown Length. */
export function StartReading({
  item,
  page,
  again = false,
  isLead = false,
}: Readonly<{ item: OwnLibraryItem; page: ActingPage; again?: boolean; isLead?: boolean }>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const [asking, setAsking] = useState(false);
  const startedRef = useRef(false);
  const start = useStartReading(item);
  const isAsked = isLengthUnknown(item.edition);
  const failure = start.error ? t(errorMessageKey(start.error)) : null;

  const begin = (length?: LengthChange) => {
    page.keepInPlace();
    start.mutate(length, {
      onSuccess: () => {
        startedRef.current = true;
        // The dialog, when open, closes only now: a failure keeps what was typed.
        if (asking) setAsking(false);
        else page.takeFocus();
      },
    });
  };

  const button = (
    <Button
      // Sage where it is what a page is for; on a shelf it is one of many.
      variant={isLead ? 'default' : 'outline'}
      size='sm'
      className={isLead ? 'max-sm:h-11' : 'max-sm:h-11 max-sm:px-2'}
      disabled={start.isPending}
      aria-label={t(again ? 'actions.readAgainBook' : 'actions.startBook', { title: item.edition.title })}
      onClick={() => {
        // With a Length to ask for, the press opens the dialog instead.
        if (!isAsked) begin();
      }}
    >
      {t(again ? 'actions.readAgain' : 'actions.start')}
    </Button>
  );
  const trigger = isAsked ? <DialogTrigger asChild>{button}</DialogTrigger> : button;

  return (
    <Dialog
      open={asking}
      onOpenChange={(open) => {
        // Kept open while saving: closing would free Start for a second press.
        if (!open && start.isPending) return;
        if (open) startedRef.current = false;
        else start.reset();
        setAsking(open);
      }}
    >
      {item.reading_status === 'not_started' || (again && item.reading_status !== 'reading') ? trigger : null}
      {failure && !asking ? <ErrorAlert>{failure}</ErrorAlert> : null}
      <LengthDialog
        format={item.edition.format}
        error={failure}
        isBusy={start.isPending}
        onStart={begin}
        onCloseAutoFocus={(event) => {
          // Once started, the button to go back to is gone.
          if (!startedRef.current) return;
          event.preventDefault();
          page.takeFocus();
        }}
      />
    </Dialog>
  );
}
