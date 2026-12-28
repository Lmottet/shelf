// A pending Link request: the token from the fragment of `/link-discord#<token>`. A fragment reaches no
// server, so it is kept in this tab and taken out of the address before anything else: the sign-in
// that may follow puts the address in a query string.

const storageKey = 'shelf.discordLinkRequest';

export function rememberLinkRequest(token: string): void {
  sessionStorage.setItem(storageKey, token);
}

export function rememberedLinkRequest(): string | undefined {
  return sessionStorage.getItem(storageKey) ?? undefined;
}

export function forgetLinkRequest(): void {
  sessionStorage.removeItem(storageKey);
}
