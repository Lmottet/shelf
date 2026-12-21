import { describe, expect, it } from 'vitest';

import { followColorScheme } from './color-scheme';

/** A stand-in for `matchMedia('(prefers-color-scheme: dark)')` whose answer a test can change. */
class SystemScheme extends EventTarget {
  #isDark: boolean;

  constructor(isDark: boolean) {
    super();
    this.#isDark = isDark;
  }

  get matches() {
    return this.#isDark;
  }

  change(isDark: boolean) {
    this.#isDark = isDark;
    this.dispatchEvent(new Event('change'));
  }
}

describe('followColorScheme', () => {
  it('applies the dark theme when the system is dark', () => {
    const root = document.createElement('html');
    followColorScheme({ root, query: new SystemScheme(true) });
    expect(root).toHaveClass('dark');
  });

  it('applies the light theme when the system is light', () => {
    const root = document.createElement('html');
    root.classList.add('dark');
    followColorScheme({ root, query: new SystemScheme(false) });
    expect(root).not.toHaveClass('dark');
  });

  it('follows the system when it changes, until stopped', () => {
    const root = document.createElement('html');
    const scheme = new SystemScheme(false);
    const stop = followColorScheme({ root, query: scheme });

    scheme.change(true);
    expect(root).toHaveClass('dark');

    stop();
    scheme.change(false);
    expect(root).toHaveClass('dark');
  });
});
