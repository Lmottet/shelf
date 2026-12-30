import { createHash } from 'node:crypto';

import { describe, expect, it } from 'vitest';

import { securityHeaders } from './libs/security-headers.ts';

const script = "\n      document.documentElement.classList.add('dark');\n    ";
const html = `<head><script>${script}</script><script type="module" src="/assets/a.js"></script></head>`;
const dsn = 'https://key@o1.ingest.de.sentry.io/2';
const headers = securityHeaders('https://api.example.test/', html, dsn);

function directive(name: string): string[] {
  const policy = /Content-Security-Policy: (.*)/.exec(headers)?.[1] ?? '';
  const found = policy.split('; ').find((part) => part.startsWith(`${name} `));
  return found?.split(' ').slice(1) ?? [];
}

const hashOf = (text: string) => `'sha256-${createHash('sha256').update(text).digest('base64')}'`;

describe('the headers every page of the web app is served with', () => {
  it('applies them to every path', () => {
    expect(headers.startsWith('/*\n')).toBe(true);
  });

  it('runs only the app its own scripts and the inline ones index.html holds, and WebAssembly to read barcodes', () => {
    expect(directive('script-src')).toEqual(["'self'", "'wasm-unsafe-eval'", hashOf(script)]);
  });

  it('hashes an inline script as the browser reads it, whatever the line endings', () => {
    expect(securityHeaders('https://api.example.test', html.replaceAll('\n', '\r\n'), dsn)).toBe(headers);
  });

  it('finds an inline script however its tags are written', () => {
    const shouted = `<head><SCRIPT>${script}</SCRIPT ></head>`;
    expect(securityHeaders('https://api.example.test', shouted, dsn)).toBe(headers);
  });

  it('lets the app call its API, send its error reports to the EU, and nothing else', () => {
    expect(directive('connect-src')).toEqual(["'self'", 'https://api.example.test', 'https://o1.ingest.de.sentry.io']);
  });

  it('lets an Admin upload a Post’s images to storage', () => {
    const built = securityHeaders('https://api.example.test', html, undefined, 'https://account.r2.cloudflarestorage.com');
    expect(built).toContain("connect-src 'self' https://api.example.test https://account.r2.cloudflarestorage.com;");
  });

  it('allows no reporting host in a build without a DSN', () => {
    expect(securityHeaders('https://api.example.test', html)).toContain("connect-src 'self' https://api.example.test;");
  });

  it('shows covers from any https host', () => {
    expect(directive('img-src')).toEqual(["'self'", 'data:', 'https:']);
  });

  it('refuses framing, sniffing and plain http', () => {
    expect(directive('frame-ancestors')).toEqual(["'none'"]);
    expect(headers).toContain('  X-Frame-Options: DENY\n');
    expect(headers).toContain('  X-Content-Type-Options: nosniff\n');
    expect(headers).toContain('  Strict-Transport-Security: max-age=31536000\n');
    expect(headers).toContain('  Referrer-Policy: strict-origin-when-cross-origin\n');
  });

  it('lets the app, and no frame of another site, use the camera to scan a book', () => {
    expect(headers).toContain('  Permissions-Policy: camera=(self), geolocation=(), microphone=()\n');
  });
});
