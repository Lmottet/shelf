import '@/global.css';

import { useEffect } from 'react';

import { QueryClientProvider } from '@tanstack/react-query';

import { Stack } from 'expo-router';
import { StatusBar } from 'expo-status-bar';

import { connectApi } from '@/api';
// First: a missing or invalid configuration fails here, at startup, naming the variable.
import { env } from '@/config';
import { useDeviceLanguage } from '@/i18n';
import { queryClient } from '@/lib/query-client';
import { session, useSession } from '@/session';

connectApi(env.apiUrl);

export default function RootLayout() {
  useDeviceLanguage();
  const status = useSession((s) => s.status);

  useEffect(() => {
    void session.getState().bootstrap();
  }, []);

  // The stored Session is read once at launch; until then there is nothing to show.
  if (status === 'loading') return null;

  // Each status opens only its own group, so no screen is reachable in the wrong status.
  return (
    <QueryClientProvider client={queryClient}>
      <StatusBar style='auto' />
      <Stack screenOptions={{ headerShown: false }}>
        <Stack.Protected guard={status === 'signedOut'}>
          <Stack.Screen name='(auth)' />
        </Stack.Protected>
        <Stack.Protected guard={status === 'needsDisplayName'}>
          <Stack.Screen name='(display-name)' />
        </Stack.Protected>
        <Stack.Protected guard={status === 'signedIn'}>
          <Stack.Screen name='(app)' />
        </Stack.Protected>
      </Stack>
    </QueryClientProvider>
  );
}
