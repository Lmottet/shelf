// The token of a Link request, from the fragment of `/link-discord#<token>`. A fragment reaches no
// server, so it is kept in this tab and taken out of the address before anything else: the sign-in
// that may follow puts the address in a query string.

const storageKey = 'shelf.discordLinkToken';

export function rememberLinkToken(token: string): void {
  sessionStorage.setItem(storageKey, token);
}

export function rememberedLinkToken(): string | undefined {
  return sessionStorage.getItem(storageKey) ?? undefined;
}

export function forgetLinkToken(): void {
  sessionStorage.removeItem(storageKey);
}
