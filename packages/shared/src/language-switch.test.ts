import { describe, expect, it } from 'vitest';

import { createLanguageSwitch, type Language } from './index';

/** An app showing `fr`, whose saves wait until the test answers them, in order. */
function app() {
  let shown: Language = 'fr';
  const saves: { language: Language; succeed: () => void; fail: () => void }[] = [];
  const languageSwitch = createLanguageSwitch({
    current: () => shown,
    show: (language) => {
      shown = language;
    },
    save: (language) =>
      new Promise<void>((resolve, reject) => {
        saves.push({
          language,
          succeed: resolve,
          fail: () => {
            reject(new Error('not saved'));
          },
        });
      }),
  });
  return { ...languageSwitch, saves, shown: () => shown, sent: () => saves.map((save) => save.language) };
}

/** Lets what is already settled run its course. */
async function settle() {
  for (let turn = 0; turn < 20; turn++) await Promise.resolve();
}

describe('switching language', () => {
  it('shows the language before it is saved', async () => {
    const a = app();
    const switching = a.switchTo('en');
    expect(a.shown()).toBe('en');

    await settle();
    a.saves[0]?.succeed();
    await switching;
    expect(a.shown()).toBe('en');
    expect(a.sent()).toEqual(['en']);
  });

  it('goes back to the saved language when saving fails', async () => {
    const a = app();
    const switching = a.switchTo('en');
    await settle();
    a.saves[0]?.fail();

    await expect(switching).rejects.toThrow('not saved');
    expect(a.shown()).toBe('fr');
  });

  it('sends one save at a time, and only the last choice', async () => {
    const a = app();
    const all = [a.switchTo('en'), a.switchTo('fr'), a.switchTo('en'), a.switchTo('fr')];
    await settle();
    // The first three were overtaken before anything was sent.
    expect(a.sent()).toEqual(['fr']);

    const next = a.switchTo('en');
    await settle();
    expect(a.sent()).toEqual(['fr']);
    a.saves[0]?.succeed();
    await settle();
    expect(a.sent()).toEqual(['fr', 'en']);
    a.saves[1]?.succeed();
    await Promise.all([...all, next]);
    expect(a.shown()).toBe('en');
  });

  it('keeps a newer choice when an older save fails', async () => {
    const a = app();
    const first = a.switchTo('en');
    await settle();
    const second = a.switchTo('fr');
    a.saves[0]?.fail();
    await first;
    expect(a.shown()).toBe('fr');

    await settle();
    a.saves[1]?.succeed();
    await second;
    expect(a.shown()).toBe('fr');
  });

  it('goes back to the last language saved, not the first', async () => {
    const a = app();
    const first = a.switchTo('en');
    await settle();
    const second = a.switchTo('fr');
    a.saves[0]?.succeed();
    await first;
    await settle();
    a.saves[1]?.fail();

    await expect(second).rejects.toThrow('not saved');
    expect(a.shown()).toBe('en');
  });
});

describe('a Me asked for around a switch', () => {
  it('is trusted when no switch was under way', async () => {
    const a = app();
    const switching = a.switchTo('en');
    await settle();
    a.saves[0]?.succeed();
    await switching;

    expect(a.watch()()).toBe(false);
  });

  it('may be older when asked before the switch, or while it was saved', async () => {
    const a = app();
    const wasOutdatedBefore = a.watch();
    const switching = a.switchTo('en');
    const wasOutdatedDuring = a.watch();
    await settle();
    a.saves[0]?.succeed();
    await switching;

    expect(wasOutdatedBefore()).toBe(true);
    expect(wasOutdatedDuring()).toBe(true);
  });
});
