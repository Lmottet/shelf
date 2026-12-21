import { QueryClient } from '@tanstack/react-query';

/** The app's one query cache. The Session clears it on sign-out and when a Session ends. */
export const queryClient = new QueryClient();
