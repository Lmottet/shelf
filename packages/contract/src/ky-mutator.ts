import ky, { HTTPError } from 'ky';

// Minimal glue: the generated code calls kyFetch(url, init) and expects the
// { data, status, headers } shape for every response (including errors).
let baseUrl = '';
let credentials: RequestCredentials = 'include';
let bearer: (() => string | undefined) | undefined;
export const configure = (c: { baseUrl: string; credentials?: RequestCredentials; bearer?: () => string | undefined }) => {
  baseUrl = c.baseUrl; credentials = c.credentials ?? 'include'; bearer = c.bearer;
};

export const kyFetch = async <T>(url: string, init: RequestInit): Promise<T> => {
  const headers = new Headers(init.headers);
  const tok = bearer?.();
  if (tok) headers.set('Authorization', `Bearer ${tok}`);
  const res = await ky(baseUrl + url, { ...init, headers, credentials, throwHttpErrors: false, retry: 0 });
  const text = await res.text();
  const ct = res.headers.get('content-type') ?? '';
  const data = text && /json/.test(ct) ? JSON.parse(text) : text || undefined;
  return { data, status: res.status, headers: res.headers } as T;
};
export type ErrorType<E> = E;
export { HTTPError };
