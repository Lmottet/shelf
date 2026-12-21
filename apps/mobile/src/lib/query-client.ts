import { QueryClient } from '@tanstack/react-query';

import { queryDefaults } from '@shelf/shared';

/** The app's one query cache, with the retry policy both apps share. The Session clears it when it ends. */
export const queryClient = new QueryClient({ defaultOptions: queryDefaults });
