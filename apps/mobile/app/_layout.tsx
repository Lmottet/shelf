import '@/global.css';

import { QueryClientProvider } from '@tanstack/react-query';

import { Stack } from 'expo-router';
import { StatusBar } from 'expo-status-bar';

import { connectApi } from '@/api';
// First: a missing or invalid configuration fails here, at startup, naming the variable.
import { env } from '@/config';
import { useDeviceLanguage } from '@/i18n';
import { queryClient } from '@/lib/query-client';

connectApi(env.apiUrl);

export default function RootLayout() {
  useDeviceLanguage();
  return (
    <QueryClientProvider client={queryClient}>
      <StatusBar style='auto' />
      <Stack screenOptions={{ headerShown: false }} />
    </QueryClientProvider>
  );
}
