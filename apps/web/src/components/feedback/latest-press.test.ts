import { describe, expect, it, vi } from 'vitest';

import { latestPress } from './latest-press';

const press = (submittedAt: number, error: Error | null = null) => ({ submittedAt, error, reset: vi.fn<() => void>() });
const refused = new Error('refused');

describe('latestPress', () => {
  it('has nothing to say before any press', () => {
    expect(latestPress(press(0), press(0))).toMatchObject({ error: null, submittedAt: 0 });
  });

  it('says what the last press came to, wherever it is listed', () => {
    const older = press(1, new Error('older'));
    const newer = press(2, refused);
    expect(latestPress(newer, older).error).toBe(refused);
    expect(latestPress(older, newer).error).toBe(refused);
  });

  it('drops an older refusal as soon as another press is made', () => {
    expect(latestPress(press(1, refused), press(2)).error).toBeNull();
  });

  it('takes the later listed of two presses made at once, as one that follows another is', () => {
    expect(latestPress(press(1), press(1, refused)).error).toBe(refused);
  });

  it('nests', () => {
    const inner = latestPress(press(1), press(3, refused));
    expect(latestPress(inner, press(2)).error).toBe(refused);
  });

  it('resets every one of them, so that no older refusal comes back', () => {
    const all = [press(1, refused), press(2, refused)];
    latestPress(...all).reset();
    for (const one of all) expect(one.reset).toHaveBeenCalledOnce();
  });
});
