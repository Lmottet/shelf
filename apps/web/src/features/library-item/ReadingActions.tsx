import { useState } from 'react';

import { Check, Undo2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
import { Button } from '@/components/ui/button';
import { today } from '@/domain/library-item/item';
import { isLengthUnknown } from '@/domain/library-item/length';
import { useFinishReading, useRating } from '@/domain/library-item/queries';
import { useChangeReading } from '@/domain/library-item/record';

import { AddLength } from './LengthDialog';
import type { ActingPage } from './page';
import { isAtEnd } from './position';
import { RatingInput } from './Rating';
import { ReadingMenu } from './ReadingMenu';
import { StartReading } from './StartReading';

/** What a Reading just came to during this visit. */
type Ended = 'finished' | 'stopped' | null;

export interface ReadingOptions {
  /** It was finished somewhere else, and not yet said so here. */
  finishedElsewhere?: boolean;
  /** Start is what the page is for. */
  isStartLead?: boolean;
  /** Many books stand together: Start is an icon. */
  isCompact?: boolean;
  /** What the menu beside Finish holds; none where the page shows Stop itself. */
  menu?: 'none' | 'stop' | 'all';
  /** Offers a missing Length beside a book just started here, so that starting never waits for it. */
  isLengthOffered?: boolean;
}

interface ReadingActionsProps extends Required<Omit<ReadingOptions, 'finishedElsewhere'>> {
  item: OwnLibraryItem;
  page: ActingPage;
  ended: Ended;
  /** Ended by a press on this page, so that the press can be taken back. */
  isUndoable: boolean;
  onEnded: (ended: Ended) => void;
  onStarted: () => void;
}

/** Says a book just finished is so, and takes its rating. */
function Rate({ item, page }: Readonly<Pick<ReadingActionsProps, 'item' | 'page'>>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const rate = useRating(item);
  const rating = rate.isPending ? rate.variables : item.rating;
  return (
    <>
      <RatingInput
        title={item.edition.title}
        rating={rating ?? 0}
        onRate={(picked) => {
          page.keepInPlace();
          rate.mutate(picked);
        }}
      />
      {rate.error ? <ErrorAlert>{t(errorMessageKey(rate.error))}</ErrorAlert> : null}
    </>
  );
}

/** Asked once the last page is logged; there before it says anything, so that it is announced. */
function AskFinished({ isShown }: Readonly<{ isShown: boolean }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <p role='status' className='text-sm font-semibold empty:sr-only'>
      {isShown ? t('progress.finished') : null}
    </p>
  );
}

/** On a shelf, three books abreast on a phone: the icon alone, so that the menu stays beside it. */
function FinishButton({ title, isShelf, isBusy, onFinish }: Readonly<{ title: string; isShelf: boolean; isBusy: boolean; onFinish: () => void }>) {
  const { t } = useTranslation('libraryItem');
  return (
    <Button
      variant='outline'
      size='sm'
      className={isShelf ? 'max-sm:size-11 max-sm:px-0' : 'max-sm:h-11'}
      disabled={isBusy}
      aria-label={t('actions.finishBook', { title })}
      onClick={onFinish}
    >
      <Check aria-hidden />
      <span className={isShelf ? 'max-sm:sr-only' : undefined}>{t('actions.finish')}</span>
    </Button>
  );
}

function Actions({
  item,
  page,
  ended,
  isUndoable,
  onEnded,
  onStarted,
  isStartLead,
  isCompact,
  menu,
  isLengthOffered,
}: Readonly<ReadingActionsProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const finish = useFinishReading(item);
  // Stopping and taking back a Finish or a Stop.
  const change = useChangeReading(item.id);
  const reading = item.reading_status === 'reading' ? item.current_reading : null;
  // Read again meanwhile: what it came to before is no longer said.
  const said = reading ? null : ended;
  const note = item.rating ? 'actions.finishedRated' : 'actions.finished';
  const [atEnd, setAtEnd] = useState(false);
  const { error } = latestPress(finish, change);

  return (
    <div className='flex flex-col items-start gap-1'>
      <div className='flex flex-wrap items-center gap-2 empty:hidden'>
        <StartReading item={item} page={page} isLead={isStartLead} isCompact={isCompact} onStarted={onStarted} />
        {reading ? (
          <FinishButton
            title={item.edition.title}
            isShelf={menu === 'all'}
            isBusy={finish.isPending}
            onFinish={() => {
              page.keepInPlace();
              finish.mutate(reading.id, {
                onSuccess: () => {
                  onEnded('finished');
                  page.takeFocus();
                },
              });
            }}
          />
        ) : null}
        {reading && menu !== 'none' ? (
          <ReadingMenu
            item={item}
            readingId={reading.id}
            withProgress={menu === 'all'}
            isBusy={change.isPending}
            onLogged={(entry) => {
              page.keepInPlace();
              setAtEnd(isAtEnd(item.edition, entry));
            }}
            onStop={() => {
              page.keepInPlace();
              change.mutate(
                { readingId: reading.id, change: { finished_on: today(), outcome: 'abandoned' } },
                {
                  onSuccess: () => {
                    onEnded('stopped');
                    page.takeFocus();
                  },
                },
              );
            }}
          />
        ) : null}
      </div>
      <AskFinished isShown={Boolean(reading) && atEnd} />
      {reading && isLengthOffered && isLengthUnknown(item.edition) ? <AddLength edition={item.edition} onSaved={page.takeFocus} /> : null}
      {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      <div className='flex flex-wrap items-center gap-x-2 empty:hidden'>
        {/* There before it says anything, so that what it then says is announced. */}
        <p role='status' className='text-sm empty:sr-only'>
          {said === 'finished' ? t(note) : null}
          {said === 'stopped' ? t('actions.stopped') : null}
        </p>
        {said && isUndoable && item.current_reading ? (
          <Button
            variant='ghost'
            size='sm'
            className='max-sm:h-11'
            disabled={change.isPending}
            aria-label={t('actions.undoBook', { title: item.edition.title })}
            onClick={() => {
              const readingId = item.current_reading?.id;
              if (!readingId) return;
              page.keepInPlace();
              // Clearing the finish date puts the Reading back in progress.
              change.mutate(
                { readingId, change: { finished_on: null } },
                {
                  onSuccess: () => {
                    onEnded(null);
                    page.takeFocus();
                  },
                },
              );
            }}
          >
            <Undo2 aria-hidden />
            {t('actions.undo')}
          </Button>
        ) : null}
      </div>
      {said === 'finished' ? <Rate item={item} page={page} /> : null}
    </div>
  );
}

/**
 * Start a book not started, finish or stop one being read, take that back, then rate it: one press
 * each, dated today. `isJustFinished` lets the page leave out its own rating while the one to give
 * stands below.
 */
export function useReadingActions(
  item: OwnLibraryItem,
  page: ActingPage,
  { finishedElsewhere = false, isStartLead = false, isCompact = false, menu = 'none', isLengthOffered = false }: ReadingOptions = {},
) {
  // A book finished elsewhere and not yet said so gets the same line and rating as one finished here.
  const [ended, setEnded] = useState<{ as: Ended; here: boolean }>({ as: finishedElsewhere ? 'finished' : null, here: false });
  const [isJustStarted, setIsJustStarted] = useState(false);
  // Found out after the book was drawn: it is said then, unless this page ended the Reading itself.
  const [wasElsewhere, setWasElsewhere] = useState(finishedElsewhere);
  if (finishedElsewhere && !wasElsewhere) {
    setWasElsewhere(true);
    if (ended.as === null) setEnded({ as: 'finished', here: false });
  }
  const actions = (
    <Actions
      item={item}
      page={page}
      ended={ended.as}
      isUndoable={ended.here}
      onEnded={(as) => {
        setEnded({ as, here: true });
      }}
      isStartLead={isStartLead}
      isCompact={isCompact}
      menu={menu}
      onStarted={() => {
        setIsJustStarted(true);
      }}
      isLengthOffered={isLengthOffered && isJustStarted}
    />
  );
  return { isJustFinished: ended.as === 'finished' && item.reading_status === 'finished', actions };
}
