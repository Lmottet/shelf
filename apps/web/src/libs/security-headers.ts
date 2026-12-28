import { createHash } from 'node:crypto';

// Run by vite.config.ts in Node at build time, never in the browser.

/**
 * The `_headers` file Cloudflare reads beside the assets: the same headers on every path. `html` is
 * the built index.html, whose inline scripts the policy allows by hash; `sentryDsn` is where this
 * build sends its error reports (ADR 0015), if it sends any.
 */
export function securityHeaders(apiUrl: string, html: string, sentryDsn?: string): string {
  // An origin leaves the DSN's key behind.
  const called = [apiUrl, sentryDsn].filter((url) => url !== undefined).map((url) => new URL(url).origin);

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
    `connect-src 'self' ${called.join(' ')}`,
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
