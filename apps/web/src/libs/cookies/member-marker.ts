// The cookie that says "a member uses this browser" (ADR 0013). The app sets and removes it, the
// Worker reads it on `/`. It grants nothing.

const name = 'shelf_member';
const marker = `${name}=1`;

/** 400 days, the longest a browser keeps a cookie. */
const lifetime = 34_560_000;

export function memberCookie(isSecure: boolean): string {
  return `${marker}; Path=/; Max-Age=${String(lifetime)}; SameSite=Lax${isSecure ? '; Secure' : ''}`;
}

export function hasMemberMarker(cookies: string): boolean {
  return cookies.split(';').some((cookie) => cookie.trim() === marker);
}

export function rememberMember(): void {
  document.cookie = memberCookie(globalThis.location.protocol === 'https:');
}

export function forgetMember(): void {
  document.cookie = `${name}=; Path=/; Max-Age=0`;
}
