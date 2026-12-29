import { createContext, use, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';

import { useRouter, useRouterState } from '@tanstack/react-router';

import { ArrowLeft, Maximize2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';

/** The entries of the list a page was opened from, drawn by that list from live data. */
type Entries = ReactNode;

interface Held {
  entries: Entries;
  /** The addresses these entries lead to, by their start: the list is dropped on leaving them. */
  under: string;
  /** The address of the list, so that the navigation can keep its place marked. */
  from: string;
  /** Where the list stands in the history, to go straight back to it. */
  at: number;
}

interface Beside {
  entries: Entries;
  from: string | null;
  /** How far back in the history the list is. */
  stepsBack: number;
  /** The entry chosen last, to mark it alone when a list holds its address twice. */
  picked: { key: string; pathname: string } | null;
  pick: (picked: { key: string; pathname: string }) => void;
  keep: (entries: Entries, under: string) => void;
}

const BesideContext = createContext<Beside>({
  entries: null,
  from: null,
  stepsBack: 0,
  picked: null,
  pick: () => undefined,
  keep: () => undefined,
});

/** Kept in memory alone, so that a reload or a direct link shows a page by itself. */
export function BesideProvider({ children }: Readonly<{ children: ReactNode }>) {
  const [held, setHeld] = useState<Held | null>(null);
  const pathname = useRouterState({ select: ({ location }) => location.pathname });

  // Adjusted while rendering, on a change of address only: a list sets it just before leaving for an entry.
  const [seenPathname, setSeenPathname] = useState(pathname);
  if (seenPathname !== pathname) {
    setSeenPathname(pathname);
    if (held && !pathname.startsWith(held.under)) setHeld(null);
  }

  const index = useRouterState({ select: ({ location }) => location.state.__TSR_index });
  const [picked, setPicked] = useState<{ key: string; pathname: string } | null>(null);
  const value = useMemo(
    () => ({
      entries: held?.entries ?? null,
      from: held?.from ?? null,
      stepsBack: held ? index - held.at : 0,
      picked,
      pick: setPicked,
      keep: (entries: Entries, under: string) => {
        setPicked(null);
        setHeld({ entries, under, from: pathname, at: index });
      },
    }),
    [held, pathname, index, picked],
  );
  return <BesideContext value={value}>{children}</BesideContext>;
}

export const useBeside = () => use(BesideContext);

/** A page alone, or, opened from a list, with that list in a narrow column from 1024 px. */
export function WithBeside({ children }: Readonly<{ children: ReactNode }>) {
  const { t } = useTranslation();
  const router = useRouter();
  const { entries, stepsBack } = useBeside();
  const listRef = useRef<HTMLElement>(null);
  const pathname = useRouterState({ select: ({ location }) => location.pathname });

  useEffect(() => {
    // The side list alone: `scrollIntoView` would move the page too.
    const list = listRef.current;
    const open = list?.querySelector('[aria-current="page"]');
    if (!list || !open) return;
    const at = open.getBoundingClientRect();
    const frame = list.getBoundingClientRect();
    list.scrollTop += at.top - frame.top - (frame.height - at.height) / 2;
  }, [pathname]);

  if (!entries) return <>{children}</>;
  return (
    <div className='grid gap-8 lg:grid-cols-[18rem_minmax(0,1fr)]'>
      <nav
        ref={listRef}
        aria-label={t('beside.list')}
        className='sticky top-4 max-h-[calc(100svh-7rem)] self-start overflow-y-auto pr-2 max-lg:hidden'
      >
        <ul className='flex flex-col gap-1'>{entries}</ul>
      </nav>
      <div className='flex flex-col items-start gap-4'>
        <Button
          variant='outline'
          size='sm'
          onClick={() => {
            // Straight to the list, past any other edition or person's copy opened since.
            router.history.go(-Math.max(stepsBack, 1));
          }}
        >
          <ArrowLeft aria-hidden className='lg:hidden' />
          <Maximize2 aria-hidden className='max-lg:hidden' />
          <span className='lg:hidden'>{t('beside.back')}</span>
          <span className='max-lg:hidden'>{t('beside.fullView')}</span>
        </Button>
        {children}
      </div>
    </div>
  );
}
