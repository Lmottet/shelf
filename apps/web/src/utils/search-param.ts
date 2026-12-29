import { z } from 'zod/mini';

/** A value of the address: left out when it is missing or not what the schema takes. */
export const lenient = <Schema extends z.core.$ZodType>(schema: Schema) => z.catch(z.optional(schema), undefined);

/** Typed text. The router reads `?q=1` as a number. */
export const textParam = lenient(z.coerce.string());
