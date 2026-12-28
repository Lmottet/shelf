// Run by vite.config.ts in Node at build time, never in the browser.

/**
 * A source map upload that fails, Sentry being down say, must not hold a deploy: it is a warning
 * GitHub Actions shows, which its command syntax wants on one line with `%` escaped.
 */
export function warnOfFailedUpload(error: Error): void {
  const said = error.message.replaceAll('%', '%25').replaceAll(/[\r\n]+/g, ' ');
  console.log(`::warning::Source maps not uploaded to Sentry: this release’s stacks stay minified. ${said}`);
}
