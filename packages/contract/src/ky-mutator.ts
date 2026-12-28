import ky from 'ky';

// Minimal glue: the generated code calls kyFetch(url, init) and expects the
// { data, status, headers, request } shape for every response (including errors).
let baseUrl = '';
let credentials: RequestCredentials = 'include';
let bearer: (() => string | undefined) | undefined;
// The API host sleeps when idle and takes about a minute to wake: ky's own default (10 s) would
// give up first, so every app gets this one unless it passes its own (or false).
const defaultTimeout = 90_000;
let timeout: number | false = defaultTimeout;

/** Points every generated call at the API. Call it once, at startup, before the first call. */
export const configure = (c: { baseUrl: string; credentials?: RequestCredentials; bearer?: () => string | undefined; timeout?: number | false }) => {
  baseUrl = c.baseUrl;
  credentials = c.credentials ?? 'include';
  bearer = c.bearer;
  timeout = c.timeout ?? defaultTimeout;
};

export const kyFetch = async <T>(url: string, init: RequestInit): Promise<T> => {
  const headers = new Headers(init.headers);
  const tok = bearer?.();
  if (tok) headers.set('Authorization', `Bearer ${tok}`);
  const res = await ky(baseUrl + url, { ...init, headers, credentials, timeout, throwHttpErrors: false, retry: 0 });
  const text = await res.text();
  const ct = res.headers.get('content-type') ?? '';
  const data = text && /json/.test(ct) ? JSON.parse(text) : text || undefined;
  // `request` says which operation answered, for the apps' error reports.
  return { data, status: res.status, headers: res.headers, request: { method: init.method ?? 'GET', path: url } } as T;
};
