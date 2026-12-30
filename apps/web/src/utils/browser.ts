// What an error report says about the browser (ADR 0015): a name from the lists below and its major
// version, never a piece of the user agent itself.

/** In this order: the others name Chrome or Safari too. */
const browsers = [
  ['Edge', /\bEdg(?:A|iOS)?\/(\d+)/],
  ['Opera', /\bOPR\/(\d+)/],
  ['Samsung Internet', /\bSamsungBrowser\/(\d+)/],
  ['Firefox', /\b(?:Firefox|FxiOS)\/(\d+)/],
  ['Chrome', /\b(?:Chrome|CriOS)\/(\d+)/],
  ['Safari', /\bVersion\/(\d+)(?:\.\d+)* (?:Mobile\/\w+ )?Safari\//],
] as const;

/** In this order: iOS says "like Mac OS X", and Android says "Linux". */
const systems = [
  ['iOS', /\b(?:iPhone|iPad|iPod)\b/],
  ['Android', /\bAndroid\b/],
  ['Windows', /\bWindows\b/],
  ['ChromeOS', /\bCrOS\b/],
  ['macOS', /\bMacintosh\b/],
  ['Linux', /\bLinux\b/],
] as const;

/** `touchPoints` tells an iPad, which says it is a Mac, from one. */
export function describeBrowser(userAgent: string, touchPoints = 0): { browser?: string; os?: string } {
  let browser: string | undefined;
  for (const [name, pattern] of browsers) {
    const major = pattern.exec(userAgent)?.[1];
    if (major !== undefined) {
      browser = `${name} ${major}`;
      break;
    }
  }
  const os = systems.find(([, pattern]) => pattern.test(userAgent))?.[0];
  return { browser, os: os === 'macOS' && touchPoints > 1 ? 'iOS' : os };
}
