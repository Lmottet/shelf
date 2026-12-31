import { describe, expect, it } from 'vitest';

import { canStopAtOnce, isOverADayOld, stopRequest, stopState } from './stop';

const started = '2026-03-01T10:00:00Z';
const after = (hours: number) => Date.parse(started) + hours * 3_600_000;

const asks = { unit: 'page', current: 12 } as const;
const running = { started_at: started, paused_at: null, asks: null };
const paused = { ...running, paused_at: '2026-03-01T11:00:00Z' };
const positioned = { ...running, asks };
const pausedPositioned = { ...paused, asks };
/** A press of Stop, `pressed` hours after the start (`null`: not yet), looked at `hours` after it. */
const at = (pressed: number | null, hours: number, isRefused = false) => ({
  pressedAt: pressed === null ? null : after(pressed),
  isRefused,
  now: after(hours),
});

describe('a timer', () => {
  it('is old after a day', () => {
    expect(isOverADayOld(running, after(24))).toBe(false);
    expect(isOverADayOld(running, after(25))).toBe(true);
  });

  it.each([
    ['nothing is asked', running, 1, true],
    ['a position is asked', positioned, 1, false],
    ['it ran over a day', running, 25, false],
    ['it was paused, a day ago or more', paused, 25, true],
  ])('stops at once or not when %s', (_, sitting, hours, expected) => {
    expect(canStopAtOnce(sitting, after(hours))).toBe(expected);
  });
});

describe('what a Stop asks for', () => {
  it('is nothing before it is pressed', () => {
    expect(stopState(positioned, at(null, 25))).toEqual({ step: 'offered' });
  });

  it('is the position, when the book needs one', () => {
    expect(stopState(positioned, at(1, 1))).toEqual({ step: 'position', asks });
  });

  it('is the end of a timer left running over a day', () => {
    expect(stopState(running, at(25, 25))).toEqual({ step: 'end', asks: null });
    expect(stopState(positioned, at(25, 25))).toEqual({ step: 'end', asks });
  });

  it('is not the end of one paused: it ended then', () => {
    expect(stopState(pausedPositioned, at(25, 25))).toEqual({ step: 'position', asks });
  });

  it('is the end once the API has refused it as too long, pressed or not', () => {
    expect(stopState(running, at(null, 1, true))).toEqual({ step: 'end', asks: null });
  });

  it('is offered again if there is no longer anything to ask', () => {
    expect(stopState(running, at(1, 1))).toEqual({ step: 'offered' });
  });
});

describe('the Stop that is sent', () => {
  const pressedAt = after(1);
  const now = pressedAt + 90_000;

  it('says how long ago Stop was pressed, while the timer still ran', () => {
    expect(stopRequest(running, { position: 20 }, { pressedAt, now, step: 'position' })).toEqual({ position: 20, ended_seconds_ago: 90 });
  });

  it.each([
    ['it was paused', paused, pressedAt],
    ['it was not pressed first', running, null],
  ])('says nothing of it when %s', (_, sitting, pressed) => {
    expect(stopRequest(sitting, { position: 20 }, { pressedAt: pressed, now, step: 'position' })).toEqual({ position: 20 });
  });

  it('keeps a typed end as it is', () => {
    const typed = { position: 20, ended_at: '2026-03-01T12:00:00Z' };
    expect(stopRequest(running, typed, { pressedAt, now, step: 'end' })).toEqual(typed);
  });
});
