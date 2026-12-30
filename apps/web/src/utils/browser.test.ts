import { describe, expect, it } from 'vitest';

import { describeBrowser } from './browser';

const webKit = 'AppleWebKit/605.1.15 (KHTML, like Gecko)';
const blink = 'AppleWebKit/537.36 (KHTML, like Gecko)';
const iPhone = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X)';
const mac = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)';
const android = 'Mozilla/5.0 (Linux; Android 10; K)';
const windows = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)';

describe('describeBrowser', () => {
  it.each([
    ['Safari on an iPhone', `${iPhone} ${webKit} Version/18.1 Mobile/15E148 Safari/604.1`, 5, 'Safari 18', 'iOS'],
    ['Chrome on an iPhone', `${iPhone} ${webKit} CriOS/141.0.7390.41 Mobile/15E148 Safari/604.1`, 5, 'Chrome 141', 'iOS'],
    ['an iPad, which says it is a Mac', `${mac} ${webKit} Version/18.1 Safari/605.1.15`, 5, 'Safari 18', 'iOS'],
    ['Safari on a Mac', `${mac} ${webKit} Version/18.1 Safari/605.1.15`, 0, 'Safari 18', 'macOS'],
    ['Chrome on Android', `${android} ${blink} Chrome/141.0.0.0 Mobile Safari/537.36`, 5, 'Chrome 141', 'Android'],
    ['Samsung Internet', `${android} ${blink} SamsungBrowser/28.0 Chrome/130.0.0.0 Mobile Safari/537.36`, 5, 'Samsung Internet 28', 'Android'],
    ['Firefox on Android', 'Mozilla/5.0 (Android 15; Mobile; rv:143.0) Gecko/143.0 Firefox/143.0', 5, 'Firefox 143', 'Android'],
    ['Edge on Windows', `${windows} ${blink} Chrome/141.0.0.0 Safari/537.36 Edg/141.0.0.0`, 0, 'Edge 141', 'Windows'],
    ['a page inside another app on an iPhone', `${iPhone} ${webKit} Mobile/15E148`, 5, undefined, 'iOS'],
    ['nothing it knows', 'SomethingElse/1.0', 0, undefined, undefined],
    ['no user agent', '', 0, undefined, undefined],
  ] as const)('reads %s', (_, userAgent, touchPoints, browser, os) => {
    expect(describeBrowser(userAgent, touchPoints)).toEqual({ browser, os });
  });
});
