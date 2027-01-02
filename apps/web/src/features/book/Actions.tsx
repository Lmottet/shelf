import { useRef, useState } from 'react';

import { BookDown, Bookmark, Eraser, Handshake, ListPlus, Menu, Pencil, Trash2, Undo2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Edition, OwnLibraryItem } from '@shelf/contract/model';

import { latestPress } from '@/components/feedback/latest-press';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { resumed } from '@/domain/library-item/reading';
import { useChangeReading, useClearRating, useSetOwnership } from '@/domain/library-item/record';
import { isAtHome, isLendable } from '@/domain/library-item/rules';
import { useMarkBorrowed } from '@/domain/library-item/take';
import { SeriesForm } from '@/features/edition-fields/SeriesForm';
import { useAskLender } from '@/features/library-item/LenderAsk';
import { PersonLoanForm } from '@/features/library-item/PersonLoanForm';
import { useRemoval } from '@/features/library-item/Removal';

import { Failure } from './Parts';

/** The changes to your copy. They live here, not in the menu, which is gone by the time they are answered. */
function useCopyActions(item: OwnLibraryItem, onBorrowed: () => void) {
  const change = useChangeReading(item.id);
  const clear = useClearRating(item.id);
  const set = useSetOwnership(item.id);
  const borrow = useMarkBorrowed(useAskLender());
  const removal = useRemoval(item);
  const finished = item.reading_status === 'finished' ? item.current_reading : null;
  return {
    error: latestPress(change, clear, set, borrow, removal).error,
    dialog: removal.dialog,
    remove: removal.start,
    isWished: item.ownership === 'wishlist',
    // Abandoned books keep theirs on the page: it takes the abandon back.
    resume: finished
      ? () => {
          change.mutate({ readingId: finished.id, change: resumed });
        }
      : null,
    clearRating: item.rating
      ? () => {
          clear.mutate(undefined);
        }
      : null,
    isAtHome: isAtHome(item),
    isLendable: isLendable(item.edition.format),
    toWishlist: () => {
      set.mutate('wishlist');
    },
    toBorrowed: () => {
      borrow.mutate(item, {
        onSuccess: (taken) => {
          // Closed before its Loan could be recorded: it is asked again on the page.
          if (taken && !taken.loan) onBorrowed();
        },
      });
    },
  };
}

function CopyItems({ actions, onLend }: Readonly<{ actions: ReturnType<typeof useCopyActions>; onLend: () => void }>) {
  const { t } = useTranslation('book');
  const { resume, clearRating, isAtHome, isLendable, toWishlist, toBorrowed } = actions;
  if (!resume && !clearRating && !isAtHome) return null;
  return (
    <>
      <DropdownMenuLabel className='text-xs text-muted-foreground'>{t('yourCopy')}</DropdownMenuLabel>
      {isAtHome && isLendable ? (
        <DropdownMenuItem onSelect={onLend}>
          <Handshake aria-hidden />
          {t('lend')}
        </DropdownMenuItem>
      ) : null}
      {resume ? (
        <DropdownMenuItem onSelect={resume}>
          <Undo2 aria-hidden />
          {t('unfinish')}
        </DropdownMenuItem>
      ) : null}
      {clearRating ? (
        <DropdownMenuItem onSelect={clearRating}>
          <Eraser aria-hidden />
          {t('clearRating')}
        </DropdownMenuItem>
      ) : null}
      {isAtHome ? (
        <>
          <DropdownMenuItem onSelect={toWishlist}>
            <Bookmark aria-hidden />
            {t('toWishlist')}
          </DropdownMenuItem>
          {isLendable ? (
            <DropdownMenuItem onSelect={toBorrowed}>
              <BookDown aria-hidden />
              {t('toBorrowed')}
            </DropdownMenuItem>
          ) : null}
        </>
      ) : null}
      <DropdownMenuSeparator />
    </>
  );
}

interface ShellProps {
  edition: Edition;
  /** The entries that act on your copy, above those of the book, and Remove, under them. */
  copy?: ReturnType<typeof useCopyActions>;
  itemId?: string;
}

/** Everything that is not the point of the page, behind one button. */
function Shell({ edition, copy, itemId }: Readonly<ShellProps>) {
  const { t } = useTranslation('book');
  // The lending form, or a Series form: a new one, or that of a Series.
  const [open, setOpen] = useState<'lend' | 'new' | { seriesId: string } | null>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const entry = typeof open === 'object' && open ? edition.series.find((series) => series.series_id === open.seriesId) : undefined;
  const isOpen = open === 'lend' || open === 'new' || entry !== undefined;
  const close = () => {
    setOpen(null);
  };
  let title = t('addSeries');
  if (open === 'lend') title = t('lendTo');
  else if (entry) title = t('correctSeries', { name: entry.name });

  return (
    // On a phone the button stands beside the way back, and a refusal stays here.
    <div className='flex flex-col items-start gap-2 max-sm:contents @xl:items-end'>
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <Button ref={triggerRef} variant='outline' size='sm' className='max-sm:absolute max-sm:top-0 max-sm:right-0'>
            <Menu aria-hidden />
            {t('actions')}
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align='end' className='max-w-72'>
          {copy ? (
            <CopyItems
              actions={copy}
              onLend={() => {
                setOpen('lend');
              }}
            />
          ) : null}
          <DropdownMenuLabel className='text-xs text-muted-foreground'>{t('forEveryone')}</DropdownMenuLabel>
          {edition.series.map((series) => (
            <DropdownMenuItem
              key={series.series_id}
              onSelect={() => {
                setOpen({ seriesId: series.series_id });
              }}
            >
              <Pencil aria-hidden />
              {t('correctSeries', { name: series.name })}
            </DropdownMenuItem>
          ))}
          <DropdownMenuItem
            onSelect={() => {
              setOpen('new');
            }}
          >
            <ListPlus aria-hidden />
            {t('addSeries')}
          </DropdownMenuItem>
          {copy ? (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuItem variant='destructive' onSelect={copy.remove}>
                <Trash2 aria-hidden />
                {t(copy.isWished ? 'removeWish' : 'removeBook')}
              </DropdownMenuItem>
            </>
          ) : null}
        </DropdownMenuContent>
      </DropdownMenu>
      <Failure error={copy?.error ?? null} />
      {copy?.dialog}
      <Dialog
        open={isOpen}
        onOpenChange={(next) => {
          if (!next) close();
        }}
      >
        <DialogContent
          onCloseAutoFocus={(event) => {
            // The menu item that opened it is gone.
            event.preventDefault();
            triggerRef.current?.focus();
          }}
        >
          <DialogHeader>
            <DialogTitle>{title}</DialogTitle>
            <DialogDescription>{edition.title}</DialogDescription>
          </DialogHeader>
          {open === 'lend' && itemId ? (
            <PersonLoanForm
              way='lend'
              isPlain
              editionId={edition.id}
              itemId={itemId}
              heading={t('lendTo')}
              cancel={t('cancel')}
              onSaved={close}
              onCancel={close}
            />
          ) : null}
          {open === 'new' || entry ? <SeriesForm edition={edition} entry={entry} onClose={close} /> : null}
        </DialogContent>
      </Dialog>
    </div>
  );
}

function CopyShell({ edition, item, onBorrowed }: Readonly<{ edition: Edition; item: OwnLibraryItem; onBorrowed: () => void }>) {
  const copy = useCopyActions(item, onBorrowed);
  return <Shell edition={edition} copy={copy} itemId={item.id} />;
}

/** `item` is your copy, when that is what the page shows. */
export function Actions({ edition, item, onBorrowed }: Readonly<{ edition: Edition; item?: OwnLibraryItem; onBorrowed: () => void }>) {
  return item ? <CopyShell key={item.id} edition={edition} item={item} onBorrowed={onBorrowed} /> : <Shell edition={edition} />;
}
