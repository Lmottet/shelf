/** What stopping a timer asks for, and what is then sent. */
import type { AskedPosition, RunningSitting, SittingStop } from '@shelf/contract/model';

/** The longest a Sitting lasts, as the API has it. */
const LONGEST = 24 * 60 * 60 * 1000;

type Timer = Pick<RunningSitting, 'started_at' | 'paused_at' | 'asks'>;

/** Over a day old: it is no longer paused or resumed. */
export const isOverADayOld = (sitting: Timer, now: number) => now - Date.parse(sitting.started_at) > LONGEST;

/** Too old to end now. A paused one ended when it was paused. */
const isEndDue = (sitting: Timer, now: number) => !sitting.paused_at && isOverADayOld(sitting, now);

/** Whether a press of Stop has nothing to ask before it is sent. */
export const canStopAtOnce = (sitting: Timer, now: number) => !sitting.asks && !isEndDue(sitting, now);

/**
 * Where a Stop is: still there to press, waiting for where you are, or waiting for the end too
 * (with where you are, if the book asks).
 */
export type StopState = { step: 'offered' } | { step: 'position'; asks: AskedPosition } | { step: 'end'; asks: AskedPosition | null };

interface Press {
  /** When Stop was pressed, `null` before. */
  pressedAt: number | null;
  /** The API found the timer too long to end now. */
  isRefused: boolean;
  now: number;
}

export function stopState(sitting: Timer, { pressedAt, isRefused, now }: Press): StopState {
  const asks = sitting.asks ?? null;
  if (isRefused || (pressedAt !== null && isEndDue(sitting, now))) return { step: 'end', asks };
  return pressedAt !== null && asks ? { step: 'position', asks } : { step: 'offered' };
}

/**
 * The Stop to send. One confirmed after the press ended at the press: sent as how long ago, which a
 * wrong clock on this device cannot spoil. A paused one ended already, and a typed end says it.
 */
export function stopRequest(
  sitting: Timer,
  given: SittingStop,
  { pressedAt, now, step }: { pressedAt: number | null; now: number; step: StopState['step'] },
): SittingStop {
  if (pressedAt === null || step !== 'position' || sitting.paused_at) return given;
  const ago = Math.round((now - pressedAt) / 1000);
  return ago > 0 ? { ...given, ended_seconds_ago: ago } : given;
}
