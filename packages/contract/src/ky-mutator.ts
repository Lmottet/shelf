import ky, { HTTPError } from 'ky';

// Minimal glue: the generated code calls kyFetch(url, init) and expects the
// { data, status, headers } shape for every response (including errors).
let baseUrl = '';
let credentials: RequestCredentials = 'include';
let bearer: (() => string | undefined) | undefined;
// ky's default, 10 s. A host waking from sleep can take about a minute: apps raise it (or pass false).
const defaultTimeout = 10_000;
let timeout: number | false = defaultTimeout;
export const configure = (c: {
  baseUrl: string;
  credentials?: RequestCredentials;
  bearer?: () => string | undefined;
  timeout?: number | false;
}) => {
  baseUrl = c.baseUrl; credentials = c.credentials ?? 'include'; bearer = c.bearer; timeout = c.timeout ?? defaultTimeout;
};

export const kyFetch = async <T>(url: string, init: RequestInit): Promise<T> => {
  const headers = new Headers(init.headers);
  const tok = bearer?.();
  if (tok) headers.set('Authorization', `Bearer ${tok}`);
  const res = await ky(baseUrl + url, { ...init, headers, credentials, timeout, throwHttpErrors: false, retry: 0 });
  const text = await res.text();
  const ct = res.headers.get('content-type') ?? '';
  const data = text && /json/.test(ct) ? JSON.parse(text) : text || undefined;
  return { data, status: res.status, headers: res.headers } as T;
};
export type ErrorType<E> = E;
export { HTTPError };
