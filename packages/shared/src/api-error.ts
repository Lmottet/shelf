import { z } from 'zod';

interface ContractResult {
  status: number;
  data: unknown;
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
  readonly status: number | undefined;
  /** The Problem's stable code; undefined when there was no Problem body. */
  readonly code: string | undefined;
  readonly title: string | undefined;
  readonly detail: string | undefined;
  /** The Problem's `request_id`, for support. */
  readonly requestId: string | undefined;
  readonly body: unknown;

  constructor(fields: ApiErrorFields) {
    super(describe(fields), fields.kind === 'network' ? { cause: fields.cause } : undefined);
    this.kind = fields.kind;
    this.status = fields.kind === 'network' ? undefined : fields.status;
    this.code = fields.kind === 'problem' ? fields.code : undefined;
    this.title = fields.kind === 'problem' ? fields.title : undefined;
    this.detail = fields.kind === 'problem' ? fields.detail : undefined;
    this.requestId = fields.kind === 'problem' ? fields.requestId : undefined;
    this.body = fields.kind === 'unexpected_response' ? fields.body : undefined;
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
   * Each app decides what that means (web: go to the sign-in page; mobile: forget the stored token).
   */
  onUnauthorized?: (error: ApiError) => void;
}

export type Unwrap = <R extends ContractResult>(call: Promise<R>) => Promise<Success<R>['data']>;

/**
 * Builds the one function that turns a generated `@shelf/contract` call into its data, or a thrown {@link ApiError}.
 * Pass it the promise itself (`unwrap(me())`), so that a request that never got a response becomes a `network` ApiError.
 */
export function createUnwrap(options: UnwrapOptions = {}): Unwrap {
  return async function unwrap<R extends ContractResult>(call: Promise<R>): Promise<Success<R>['data']> {
    let result: R;
    try {
      result = await call;
    } catch (error) {
      throw new ApiError({ kind: 'network', cause: error });
    }
    if (result.status >= 200 && result.status < 300) return result.data as Success<R>['data'];

    const error = toApiError(result);
    if (result.status === 401) options.onUnauthorized?.(error);
    throw error;
  };
}

function toApiError(result: ContractResult): ApiError {
  const parsed = problemSchema.safeParse(result.data);
  if (!parsed.success) return new ApiError({ kind: 'unexpected_response', status: result.status, body: result.data });
  const { code, title, detail, request_id: requestId } = parsed.data;
  return new ApiError({ kind: 'problem', status: result.status, code, title, detail, requestId });
}
