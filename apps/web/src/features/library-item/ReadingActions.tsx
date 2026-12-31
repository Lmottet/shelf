import { useState, type ReactNode } from 'react';

import { Check, Undo2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, ProgressUnit } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
import { Button } from '@/components/ui/button';
import { isLengthUnknown } from '@/domain/library-item/length';
import { useFinishReading, useRating } from '@/domain/library-item/queries';
import { endedToday, resumed } from '@/domain/library-item/reading';
import { useChangeReading } from '@/domain/library-item/record';
import { usePauseSitting, useResumeSitting, useRunningSitting } from '@/domain/library-item/sittings';
import { isOverADayOld } from '@/domain/library-item/stop';
import { useNow } from '@/hooks/use-now';

import { AddLength } from './LengthDialog';
import type { ActingPage } from './page';
import { isAtEnd, type Typed } from './position';
import { ProgressForm } from './ProgressForm';
import { RatingInput } from './Rating';
import { ReadingMenu } from './ReadingMenu';
import { SittingTimer } from './SittingTimer';
import { StartReading } from './StartReading';

/** What a Reading just came to during this visit. */
type Ended = 'finished' | 'abandoned' | null;

/** Where the book now stands, so that "Finished?" is asked at the end. */
type OnPosition = (at: { unit: ProgressUnit; position: number }) => void;

/** The parts a page places itself. */
export interface ReadingParts {
  /** Absent while the timer runs on this book: Finish is then in the menu. */
  finish: ReactNode;
  /** For the page's own menu of a book being read, while it has no Finish button. */
  onFinish?: () => void;
  menu: ReactNode;
  /** "Finished?", asked above the buttons that answer it. */
  ask: ReactNode;
  /** What is said of what was just done, and what follows from it. */
  after: ReactNode;
  /** The field to say you got further; absent unless the book is being read. */
  field: ReactNode;
  /** The timer under its own button, which starts a Stop from what was typed; `beside` shares its row. */
  timer: (beside?: ReactNode) => ReactNode;
}

export interface ReadingOptions {
  /** It was finished somewhere else, and not yet said so here. */
  finishedElsewhere?: boolean;
  /** Many books stand together: Start is an icon. */
  isCompact?: boolean;
  /** The page places the parts itself, and offers Start where it wants it. */
  arrange?: (parts: ReadingParts) => ReactNode;
  /** What the menu beside Finish holds; none where the page offers to abandon itself. `abandon` is a card, `all` a shelf. */
  menu?: 'none' | 'abandon' | 'all';
  /** Offers a missing Length beside a book just started here, so that starting never waits for it. */
  isLengthOffered?: boolean;
}

interface ReadingActionsProps extends Required<Omit<ReadingOptions, 'finishedElsewhere' | 'arrange'>> {
  arrange: ReadingOptions['arrange'];
  change: ReturnType<typeof useChangeReading>;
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

interface FinishButtonProps {
  title: string;
  /** Beside the timer, which leads. */
  isQuiet: boolean;
  isShelf: boolean;
  isBusy: boolean;
  onFinish: () => void;
}

/** On a shelf, three books abreast on a phone: the icon alone, so that the menu stays beside it. */
function FinishButton({ title, isQuiet, isShelf, isBusy, onFinish }: Readonly<FinishButtonProps>) {
  const { t } = useTranslation('libraryItem');
  return (
    <Button
      variant={isQuiet ? 'ghost' : 'outline'}
      size='sm'
      className={isShelf ? 'max-sm:size-11 max-sm:px-0' : 'h-9 max-sm:h-11'}
      disabled={isBusy}
      aria-label={t('actions.finishBook', { title })}
      onClick={onFinish}
    >
      <Check aria-hidden />
      <span className={isShelf ? 'max-sm:sr-only' : undefined}>{t('actions.finish')}</span>
    </Button>
  );
}

interface AfterProps extends Pick<ReadingActionsProps, 'item' | 'page' | 'isUndoable' | 'onEnded'> {
  said: Ended;
  wasTimed: boolean;
  /** Absent where the page places the question itself. */
  isAskingFinished?: boolean;
  isLengthAsked: boolean;
  error: Error | null;
  change: ReturnType<typeof useChangeReading>;
}

/** What is said of what was just done, and what follows from it. */
function After({ item, page, said, isUndoable, wasTimed, isAskingFinished, isLengthAsked, error, change, onEnded }: Readonly<AfterProps>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const note = t(item.rating ? 'actions.finishedRated' : 'actions.finished');
  const finished = wasTimed ? `${note} ${t('actions.timerSaved')}` : note;
  return (
    <div className='flex flex-col items-start gap-1 empty:hidden'>
      {isAskingFinished === undefined ? null : <AskFinished isShown={isAskingFinished} />}
      {isLengthAsked && isLengthUnknown(item.edition) ? <AddLength edition={item.edition} onSaved={page.takeFocus} /> : null}
      {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      <div className='flex flex-wrap items-center gap-x-2 empty:hidden'>
        {/* There before it says anything, so that what it then says is announced. */}
        <p role='status' className='text-sm empty:sr-only'>
          {said === 'finished' ? finished : null}
          {said === 'abandoned' ? t('actions.abandoned') : null}
        </p>
        {said && isUndoable && item.current_reading ? (
          <Button
            variant='ghost'
            size='sm'
            isTouchSized
            disabled={change.isPending}
            aria-label={t('actions.undoBook', { title: item.edition.title })}
            onClick={() => {
              const readingId = item.current_reading?.id;
              if (!readingId) return;
              page.keepInPlace();
              // Clearing the finish date puts the Reading back in progress.
              change.mutate(
                { readingId, change: resumed },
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

/** The timer on this book, and the pause a shelf keeps in its menu. */
function useItemTimer(itemId: string) {
  const running = useRunningSitting().data?.sitting;
  const timer = running?.item_id === itemId ? running : null;
  const pause = usePauseSitting();
  const resume = useResumeSitting();
  // A shelf draws this per book: only the one with the timer ticks.
  const now = useNow(timer !== null);
  // Over a day old, it is no longer paused or resumed.
  const toggle =
    timer && !isOverADayOld(timer, now)
      ? {
          isPaused: Boolean(timer.paused_at),
          onToggle: () => {
            (timer.paused_at ? resume : pause).mutate({ itemId, readingId: timer.reading_id, sittingId: timer.id });
          },
        }
      : undefined;
  return { timer, toggle, pause, resume };
}

interface CopyMenuProps extends Pick<ReadingActionsProps, 'item' | 'page' | 'onEnded'> {
  readingId: string;
  isShelf: boolean;
  isBusy: boolean;
  change: ReturnType<typeof useChangeReading>;
  onPosition: OnPosition;
  onFinish?: () => void;
  pause: ReturnType<typeof useItemTimer>['toggle'];
}

/** The menu of a book being read, with what abandoning it does. */
function CopyMenu({ item, page, readingId, isShelf, isBusy, change, onEnded, onPosition, onFinish, pause }: Readonly<CopyMenuProps>) {
  return (
    <ReadingMenu
      item={item}
      readingId={readingId}
      withProgress={isShelf}
      isBusy={isBusy}
      onFinish={onFinish}
      pause={pause}
      onLogged={(entry) => {
        page.keepInPlace();
        onPosition(entry);
      }}
      onAbandon={() => {
        page.keepInPlace();
        change.mutate(
          { readingId, change: endedToday('abandoned') },
          {
            onSuccess: () => {
              onEnded('abandoned');
              page.takeFocus();
            },
          },
        );
      }}
    />
  );
}

interface StandingProps extends Pick<ReadingActionsProps, 'item' | 'page' | 'isCompact' | 'onStarted'> {
  isShelf: boolean;
  onPosition: OnPosition;
  finish: ReactNode;
  menu: ReactNode;
  after: ReactNode;
}

/** Where the page places nothing itself: one row, with the timer in it on a shelf. */
function Standing({ item, page, isCompact, onStarted, isShelf, onPosition, finish, menu, after }: Readonly<StandingProps>) {
  const reading = item.reading_status === 'reading' ? item.current_reading : null;
  const buttons = (
    <>
      {finish}
      {menu}
    </>
  );
  return (
    <div className='flex flex-col items-start gap-1'>
      <div className='flex flex-wrap items-center gap-2 empty:hidden'>
        <StartReading item={item} page={page} isCompact={isCompact} onStarted={onStarted} />
        {isShelf ? null : buttons}
      </div>
      {isShelf ? (
        <SittingTimer
          isCompact
          itemId={item.id}
          readingId={reading?.id ?? null}
          title={item.edition.title}
          onStopped={onPosition}
          extra={reading ? buttons : undefined}
        />
      ) : null}
      {after}
    </div>
  );
}

/** The position field and the timer of a book, which share what was typed. */
function useLogging(item: OwnLibraryItem, onPosition: OnPosition): Pick<ReadingParts, 'field' | 'timer'> {
  // What was typed, which a Stop of the timer starts from.
  const [typed, setTyped] = useState<Typed | null>(null);
  const [isStopping, setIsStopping] = useState(false);
  const readingId = item.reading_status === 'reading' ? item.current_reading?.id : undefined;
  return {
    // Kept while the Stop asks with its own field, so that one field shows at a time.
    field: readingId ? (
      <div hidden={isStopping}>
        <ProgressForm item={item} readingId={readingId} draft={{ typed, setTyped }} isQuiet onSaved={onPosition} />
      </div>
    ) : null,
    timer: (beside) => (
      <SittingTimer
        itemId={item.id}
        readingId={readingId ?? null}
        title={item.edition.title}
        started={typed}
        onStopping={setIsStopping}
        extra={beside}
        onStopped={(position) => {
          setTyped(null);
          onPosition(position);
        }}
      />
    ),
  };
}

function Actions({
  item,
  page,
  ended,
  isUndoable,
  onEnded,
  onStarted,
  isCompact,
  menu,
  isLengthOffered,
  arrange,
  change,
}: Readonly<ReadingActionsProps>) {
  const finish = useFinishReading(item);
  const reading = item.reading_status === 'reading' ? item.current_reading : null;
  // Read again meanwhile: what it came to before is no longer said.
  const said = reading ? null : ended;
  const [atEnd, setAtEnd] = useState(false);
  const { timer, toggle, pause, resume } = useItemTimer(item.id);
  /** A timer ran when Finish was pressed: the API stopped it, which is said. */
  const [wasTimed, setWasTimed] = useState(false);
  const { error } = latestPress(finish, change, pause, resume);
  const isShelf = menu === 'all';
  // A page that places the parts shows one book: Finish stands quiet beside its timer.
  const isPlaced = arrange !== undefined;
  // Once the end is reached, "Finished?" has its button beside it. Else a shelf keeps it in the menu, as a book shown alone does while its timer runs.
  const isFinishShown = Boolean(reading) && (atEnd || (!isShelf && !(isPlaced && timer)));

  const isAsked = Boolean(reading) && atEnd;

  const onPosition: OnPosition = (at) => {
    setAtEnd(isAtEnd(item.edition, at));
  };
  const logging = useLogging(item, onPosition);
  const end = () => {
    if (!reading) return;
    page.keepInPlace();
    setWasTimed(timer !== null);
    finish.mutate(reading.id, {
      onSuccess: () => {
        onEnded('finished');
        page.takeFocus();
      },
    });
  };
  // For a menu, where the book has no button.
  const onFinish = isFinishShown ? undefined : end;
  const finishButton = isFinishShown ? (
    <FinishButton title={item.edition.title} isQuiet={isPlaced && !atEnd} isShelf={isShelf} isBusy={finish.isPending} onFinish={end} />
  ) : null;
  const menuButton =
    reading && menu !== 'none' ? (
      <CopyMenu
        item={item}
        page={page}
        readingId={reading.id}
        isShelf={isShelf}
        isBusy={change.isPending || finish.isPending}
        change={change}
        onEnded={onEnded}
        onPosition={onPosition}
        onFinish={onFinish}
        pause={isShelf ? toggle : undefined}
      />
    ) : null;
  const after = (
    <After
      item={item}
      page={page}
      said={said}
      isUndoable={isUndoable}
      wasTimed={wasTimed}
      isAskingFinished={arrange ? undefined : isAsked}
      isLengthAsked={Boolean(reading) && isLengthOffered}
      error={error}
      change={change}
      onEnded={onEnded}
    />
  );

  if (arrange) return <>{arrange({ finish: finishButton, onFinish, menu: menuButton, ask: <AskFinished isShown={isAsked} />, after, ...logging })}</>;

  return (
    <Standing
      item={item}
      page={page}
      isShelf={isShelf}
      isCompact={isCompact}
      onStarted={onStarted}
      onPosition={onPosition}
      finish={finishButton}
      menu={menuButton}
      after={after}
    />
  );
}

/**
 * Start a book not started, finish or abandon one being read, take that back, then rate it: one press
 * each, dated today. `isJustFinished` lets the page leave out its own rating while the one to give
 * stands below.
 */
export function useReadingActions(
  item: OwnLibraryItem,
  page: ActingPage,
  { finishedElsewhere = false, isCompact = false, menu = 'none', isLengthOffered = false, arrange }: ReadingOptions = {},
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
  // Abandoning, and taking back a Finish or an abandon.
  const change = useChangeReading(item.id);
  const actions = (
    <Actions
      change={change}
      item={item}
      page={page}
      ended={ended.as}
      isUndoable={ended.here}
      onEnded={(as) => {
        setEnded({ as, here: true });
      }}
      isCompact={isCompact}
      menu={menu}
      arrange={arrange}
      onStarted={() => {
        setIsJustStarted(true);
      }}
      isLengthOffered={isLengthOffered && isJustStarted}
    />
  );
  // For a press the page draws itself: its refusal is said with these, and the next press drops it.
  return { isJustFinished: ended.as === 'finished' && item.reading_status === 'finished', actions, change };
}
