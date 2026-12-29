// The headers the site's pages carry. vite.config.ts writes them for the built files (with the
// app's policy, security-headers.ts) and the Worker sets them on what it writes, so they're in one
// place. Plain data: the Worker imports this, so nothing of Node's.

/** On every answer, whatever its policy. */
export const commonHeaders = {
  'Strict-Transport-Security': 'max-age=31536000',
  'X-Content-Type-Options': 'nosniff',
  'X-Frame-Options': 'DENY',
  'Referrer-Policy': 'strict-origin-when-cross-origin',
  'Permissions-Policy': 'camera=(), geolocation=(), microphone=()',
};

/**
 * What the blog's pages may load. They run no script and call nothing (ADR 0013), so they are
 * allowed none, whatever a Post's text holds.
 */
export const blogPolicy = [
  `default-src 'self'`,
  `script-src 'none'`,
  // The dark tokens are a style element, and a cover's placeholder sets style attributes.
  `style-src 'self' 'unsafe-inline'`,
  // Covers are wherever the book source says.
  `img-src 'self' data: https:`,
  `font-src 'self' data:`,
  `object-src 'none'`,
  `base-uri 'none'`,
  `form-action 'none'`,
  `frame-ancestors 'none'`,
].join('; ');
