import { createHash } from 'node:crypto';

// Run by vite.config.ts in Node at build time, never in the browser.

/** Where error reports go (ADR 0015): the Sentry organization's EU ingest host. */
const errorReportsOrigin = 'https://o4512675376529408.ingest.de.sentry.io';

/**
 * The `_headers` file Cloudflare reads beside the assets: the same headers on every path. `html` is
 * the built index.html, whose inline scripts the policy allows by hash.
 */
export function securityHeaders(apiUrl: string, html: string): string {
  // The browser hashes a script after turning CRLF into LF.
  const inlineScripts = Array.from(
    html.replaceAll('\r\n', '\n').matchAll(/<script>([\s\S]*?)<\/script[^>]*>/gi),
    ([, script = '']) => `'sha256-${createHash('sha256').update(script).digest('base64')}'`,
  );

  const policy = [
    `default-src 'self'`,
    `script-src 'self' ${inlineScripts.join(' ')}`,
    // React and Radix set style attributes and inject style elements.
    `style-src 'self' 'unsafe-inline'`,
    // Covers are wherever the book source or the User says.
    `img-src 'self' data: https:`,
    `font-src 'self' data:`,
    `connect-src 'self' ${new URL(apiUrl).origin} ${errorReportsOrigin}`,
    `object-src 'none'`,
    `base-uri 'self'`,
    `form-action 'self'`,
    `frame-ancestors 'none'`,
  ];

  const headers = {
    'Content-Security-Policy': policy.join('; '),
    'Strict-Transport-Security': 'max-age=31536000',
    'X-Content-Type-Options': 'nosniff',
    'X-Frame-Options': 'DENY',
    'Referrer-Policy': 'strict-origin-when-cross-origin',
    'Permissions-Policy': 'camera=(), geolocation=(), microphone=()',
  };

  return ['/*', ...Object.entries(headers).map(([name, value]) => `  ${name}: ${value}`), ''].join('\n');
}
