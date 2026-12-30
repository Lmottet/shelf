import { useRef, useState } from 'react';

import { BookDown, Bookmark, Eraser, Handshake, ListPlus, Menu, Pencil, Play, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Edition, OwnLibraryItem } from '@shelf/contract/model';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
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
import { useChangeReading, useClearRating, useSetOwnership } from '@/domain/library-item/record';
import { SeriesForm } from '@/features/edition-fields/SeriesForm';
import { PersonLoanForm } from '@/features/library-item/PersonLoanForm';
import { useRemoval } from '@/features/library-item/Removal';

import { Failure } from './Parts';

/** The changes to your copy. They live here, not in the menu, which is gone by the time they are answered. */
function useCopyActions(item: OwnLibraryItem, onBorrowed: () => void) {
  const change = useChangeReading(item.id);
  const clear = useClearRating(item.id);
  const set = useSetOwnership(item.id);
  const removal = useRemoval(item);
  const finished = item.reading_status === 'finished' ? item.current_reading : null;
  /** An earlier refusal is not shown beside what the next entry does. */
  const forget = () => {
    change.reset();
    clear.reset();
    set.reset();
    removal.reset();
  };
  return {
    error: change.error ?? clear.error ?? set.error ?? removal.error,
    dialog: removal.dialog,
    remove: () => {
      forget();
      removal.start();
    },
    // Stopped books keep theirs on the page: it takes back the Stop.
    resume: finished
      ? () => {
          forget();
          change.mutate({ readingId: finished.id, change: { finished_on: null } });
        }
      : null,
    clearRating: item.rating
      ? () => {
          forget();
          clear.mutate(undefined);
        }
      : null,
    isAtHome: item.ownership === 'owned' && !item.lent,
    toWishlist: () => {
      forget();
      set.mutate('wishlist');
    },
    toBorrowed: () => {
      forget();
      set.mutate('borrowed', { onSuccess: onBorrowed });
    },
  };
}

function CopyItems({ actions, onLend }: Readonly<{ actions: ReturnType<typeof useCopyActions>; onLend: () => void }>) {
  const { t } = useTranslation('book');
  const { resume, clearRating, isAtHome, toWishlist, toBorrowed } = actions;
  if (!resume && !clearRating && !isAtHome) return null;
  return (
    <>
      <DropdownMenuLabel className='text-xs text-muted-foreground'>{t('yourCopy')}</DropdownMenuLabel>
      {isAtHome ? (
        <DropdownMenuItem onSelect={onLend}>
          <Handshake aria-hidden />
          {t('lend')}
        </DropdownMenuItem>
      ) : null}
      {resume ? (
        <DropdownMenuItem onSelect={resume}>
          <Play aria-hidden />
          {t('resume')}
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
          <DropdownMenuItem onSelect={toBorrowed}>
            <BookDown aria-hidden />
            {t('toBorrowed')}
          </DropdownMenuItem>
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
  const onDirty = useDirty();
  const entry = typeof open === 'object' && open ? edition.series.find((series) => series.series_id === open.seriesId) : undefined;
  const isOpen = open === 'lend' || open === 'new' || entry !== undefined;
  const close = () => {
    setOpen(null);
  };
  let title = t('addSeries');
  if (open === 'lend') title = t('lendTo');
  else if (entry) title = t('correctSeries', { name: entry.name });

  return (
    <div className='flex flex-col items-start gap-2 @xl:items-end'>
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <Button ref={triggerRef} variant='outline' size='sm' className='max-sm:h-11'>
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
                {t('removeBook')}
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
              onDirty={onDirty}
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
