import { z } from 'zod/mini';

interface ContractResult {
  status: number;
  data: unknown;
  /** What was asked: the contract's fetch glue adds it to every answer. */
  request?: { method: string; path: string };
  headers?: { get(name: string): string | null };
}

/** The members of a generated contract result whose status is 2xx. */
export type Success<R extends ContractResult> = R extends { status: infer S extends number } ? (`${S}` extends `2${string}` ? R : never) : never;

const problemSchema = z.object({
  code: z.string(),
  status: z.number(),
  title: z.string(),
  detail: z.string(),
  request_id: z.string(),
});

type ApiErrorFields =
  /** The API answered with a Problem body. */
  | { kind: 'problem'; status: number; code: string; title: string; detail: string; requestId: string }
  /** An error status without a Problem body, e.g. an HTML page from the host while the API wakes up. */
  | { kind: 'unexpected_response'; status: number; body: unknown }
  /** No response at all: offline, DNS, CORS, timeout. */
  | { kind: 'network'; cause: unknown };

/** A failed API call. Branch on `kind`, then on the Problem's stable `code`. */
export class ApiError extends Error {
  override readonly name = 'ApiError';
  readonly kind: ApiErrorFields['kind'];
  /** HTTP status; undefined for a network failure. */
  readonly status?: number;
  /** The Problem's stable code; undefined when there was no Problem body. */
  readonly code?: string;
  readonly title?: string;
  readonly detail?: string;
  /** The Problem's `request_id`, for support. */
  readonly requestId?: string;
  /** The response body when it was not a Problem. */
  readonly body?: unknown;
  /** The operation that answered, e.g. `GET /editions/{id}`: no id in it. Unset for a network failure. */
  readonly operation?: string;
  /** Seconds to wait before asking again, when the answer said (`Retry-After`). */
  readonly retryAfter?: number;

  constructor(fields: ApiErrorFields, operation?: string, retryAfter?: number) {
    super(describe(fields), fields.kind === 'network' ? { cause: fields.cause } : undefined);
    this.kind = fields.kind;
    this.operation = operation;
    this.retryAfter = retryAfter;
    switch (fields.kind) {
      case 'problem':
        this.status = fields.status;
        this.code = fields.code;
        this.title = fields.title;
        this.detail = fields.detail;
        this.requestId = fields.requestId;
        break;
      case 'unexpected_response':
        this.status = fields.status;
        this.body = fields.body;
        break;
      case 'network':
        break;
    }
  }
}

function describe(fields: ApiErrorFields): string {
  switch (fields.kind) {
    case 'problem':
      return `${fields.status} ${fields.code}: ${fields.detail} (request ${fields.requestId})`;
    case 'unexpected_response':
      return `${fields.status} without a Problem body`;
    case 'network':
      return 'network failure: no response from the API';
  }
}

export interface UnwrapOptions {
  /**
   * Called with the error on every 401, before it is thrown: the Session is missing or expired.
   * Each app decides what that means (web: go to the sign-in page; mobile: forget the stored Session).
   */
  onUnauthorized: (error: ApiError) => void;
}

export type Unwrap = <R extends ContractResult>(call: Promise<R>) => Promise<Success<R>['data']>;

/**
 * Builds the one function that turns a generated `@shelf/contract` call into its data, or a thrown {@link ApiError}.
 * Pass it the promise itself (`unwrap(getMe())`), so that a request that never got a response becomes a `network` ApiError.
 */
export function createUnwrap({ onUnauthorized }: UnwrapOptions): Unwrap {
  return async function unwrap<R extends ContractResult>(call: Promise<R>): Promise<Success<R>['data']> {
    let result: R;
    try {
      result = await call;
    } catch (error) {
      throw new ApiError({ kind: 'network', cause: error });
    }
    if (result.status >= 200 && result.status < 300) return result.data as Success<R>['data'];

    const error = toApiError(result);
    if (result.status === 401) onUnauthorized(error);
    throw error;
  };
}

/**
 * The contract's templates whose parameter is not a UUID: nothing in a path tells it apart from a
 * fixed part. A test holds this list to `openapi.json`.
 */
const NAMED = ['/blog/posts/{slug}', '/editions/by-asin/{asin}', '/me/reading-goals/{year}'].map(
  (template) => [new RegExp(`^${template.replace(/\{\w+\}/, '[^/]+')}`), template] as const,
);

/** The method and the path's template: the ids, years, ASINs and slugs of the contract's paths stand for themselves. */
function operationOf({ method, path }: NonNullable<ContractResult['request']>): string {
  let template = (path.split('?', 1)[0] ?? '').replaceAll(/[\da-f]{8}(?:-[\da-f]{4}){3}-[\da-f]{12}/gi, '{id}');
  for (const [pattern, named] of NAMED) template = template.replace(pattern, () => named);
  return `${method} ${template}`;
}

function toApiError(result: ContractResult): ApiError {
  const operation = result.request && operationOf(result.request);
  const parsed = problemSchema.safeParse(result.data);
  if (!parsed.success) return new ApiError({ kind: 'unexpected_response', status: result.status, body: result.data }, operation);
  const { code, title, detail, request_id: requestId } = parsed.data;
  const seconds = Number(result.headers?.get('retry-after') ?? NaN);
  const retryAfter = Number.isSafeInteger(seconds) && seconds > 0 ? seconds : undefined;
  return new ApiError({ kind: 'problem', status: result.status, code, title, detail, requestId }, operation, retryAfter);
}
