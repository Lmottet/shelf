import { parseEnv } from './env-schema';

/** The validated environment. vite.config.ts already refused to start without it; this catches a stale build. */
export const env = parseEnv(import.meta.env);
