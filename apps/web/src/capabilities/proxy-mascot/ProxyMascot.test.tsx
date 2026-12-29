import { act, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { ProxyMascot } from './ProxyMascot';

/** The system's "reduce motion" setting, which a test can change. */
class MotionSetting extends EventTarget {
  #isReduced = false;

  get matches() {
    return this.#isReduced;
  }

  reduce(isReduced: boolean) {
    this.#isReduced = isReduced;
    this.dispatchEvent(new Event('change'));
  }
}

/** What the browser says of where he is on the page, which a test can change. */
class Sight {
  static readonly open = new Set<Sight>();

  static set(isIntersecting: boolean) {
    for (const sight of this.open) sight.#tell([{ isIntersecting }]);
  }

  readonly #tell: (entries: { isIntersecting: boolean }[]) => void;

  constructor(tell: (entries: { isIntersecting: boolean }[]) => void) {
    this.#tell = tell;
  }

  observe() {
    Sight.open.add(this);
  }

  disconnect() {
    Sight.open.delete(this);
  }
}

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  vi.stubGlobal('IntersectionObserver', Sight);
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

function show({ isMotionReduced = false } = {}) {
  const motion = new MotionSetting();
  motion.reduce(isMotionReduced);
  vi.stubGlobal('matchMedia', () => motion);
  const { container, unmount } = render(<ProxyMascot />);
  const [cat] = container.children;
  if (!(cat instanceof HTMLElement)) throw new TypeError('nothing was drawn');
  return {
    cat,
    motion,
    unmount,
    drawing: () => cat.outerHTML,
    pupil: (attribute: 'cx' | 'rx') => Number(cat.querySelector("[data-part='leftPupil']")?.getAttribute(attribute)),
  };
}

const pass = (seconds: number) => {
  act(() => {
    vi.advanceTimersByTime(seconds * 1000);
  });
};

describe('ProxyMascot', () => {
  it('is not there for assistive technology or the keyboard', async () => {
    const { cat } = show();

    expect(cat).toHaveAttribute('aria-hidden', 'true');
    expect(screen.queryByRole('img')).not.toBeInTheDocument();
    await userEvent.setup({ advanceTimers: vi.advanceTimersByTime }).tab();
    expect(document.body).toHaveFocus();
  });

  it('moves while he is in sight, and stops when he is not', () => {
    const { drawing } = show();
    const atRest = drawing();
    pass(1);
    expect(drawing()).toBe(atRest);

    Sight.set(true);
    pass(1);
    const moved = drawing();
    expect(moved).not.toBe(atRest);

    Sight.set(false);
    pass(1);
    expect(drawing()).toBe(moved);
  });

  it('keeps still with reduced motion, and follows the setting when it changes', () => {
    const { cat, motion, drawing } = show({ isMotionReduced: true });
    const atRest = drawing();
    Sight.set(true);
    cat.click();
    pass(2);
    expect(drawing()).toBe(atRest);

    motion.reduce(false);
    pass(1);
    expect(drawing()).not.toBe(atRest);

    motion.reduce(true);
    expect(drawing()).toBe(atRest);
    pass(1);
    expect(drawing()).toBe(atRest);
  });

  it('looks at the pointer, and ahead again once it has been still for a while', () => {
    const { pupil } = show();
    const ahead = pupil('cx');
    Sight.set(true);

    globalThis.dispatchEvent(new MouseEvent('pointermove', { clientX: 900, clientY: 0 }));
    pass(1);
    expect(pupil('cx')).toBeGreaterThan(ahead + 8);

    pass(6);
    expect(pupil('cx')).toBeCloseTo(ahead, 0);
  });

  it('opens his eyes wide when clicked', () => {
    const { cat, pupil } = show();
    const calm = pupil('rx');
    Sight.set(true);

    cat.click();
    pass(0.6);

    expect(pupil('rx')).toBeGreaterThan(calm + 5);
  });

  it('leaves focus where it is when clicked', () => {
    const { cat } = show();

    // Not prevented, a press would take focus from the field being typed in.
    expect(fireEvent.mouseDown(cat)).toBe(false);
  });

  it('leaves nothing running when he goes', () => {
    const { unmount } = show();
    Sight.set(true);
    pass(0.5);

    unmount();

    expect(Sight.open.size).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('gives each drawing its own ids, so that two on a page do not share shapes', () => {
    vi.stubGlobal('matchMedia', () => new MotionSetting());
    const { container } = render(
      <>
        <ProxyMascot />
        <ProxyMascot small />
      </>,
    );
    const ids = Array.from(container.querySelectorAll('[id]'), ({ id }) => id);
    const used = Array.from(container.outerHTML.matchAll(/url\(#([^)]+)\)/g), ([, id]) => id);

    expect(new Set(ids).size).toBe(ids.length);
    expect(used.length).toBeGreaterThan(0);
    expect(ids).toEqual(expect.arrayContaining(used));
  });
});
