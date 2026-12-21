import '@/global.css';

import { useEffect } from 'react';

import { QueryClientProvider } from '@tanstack/react-query';

// One entry per weight: the packages' index files would bundle every weight (30 files) into each APK and update.
import { Inter_400Regular } from '@expo-google-fonts/inter/400Regular';
import { Inter_500Medium } from '@expo-google-fonts/inter/500Medium';
import { Inter_600SemiBold } from '@expo-google-fonts/inter/600SemiBold';
import { PlayfairDisplay_400Regular_Italic } from '@expo-google-fonts/playfair-display/400Regular_Italic';
import { PlayfairDisplay_500Medium } from '@expo-google-fonts/playfair-display/500Medium';
import { PlayfairDisplay_600SemiBold } from '@expo-google-fonts/playfair-display/600SemiBold';
import { useFonts } from 'expo-font';
import { Stack } from 'expo-router';
import { StatusBar } from 'expo-status-bar';

import { connectApi } from '@/api';
// First: a missing or invalid configuration fails here, at startup, naming the variable.
import { env } from '@/config';
import { useDeviceLanguage } from '@/i18n';
import { queryClient } from '@/lib/query-client';
import { session, useSession } from '@/session';

connectApi(env.apiUrl);

/** The faces src/global.css names, one family per weight. Loaded at runtime, so an OTA update can change them. */
const FONTS = {
  Inter_400Regular,
  Inter_500Medium,
  Inter_600SemiBold,
  PlayfairDisplay_400Regular_Italic,
  PlayfairDisplay_500Medium,
  PlayfairDisplay_600SemiBold,
};

export default function RootLayout() {
  useDeviceLanguage();
  const status = useSession((s) => s.status);
  // A font that fails to load is not fatal: the system face stands in.
  const [fontsLoaded, fontError] = useFonts(FONTS);

  useEffect(() => {
    void session.getState().bootstrap();
  }, []);

  // The stored Session is read once at launch, and the fonts load; until then there is nothing to show.
  if (status === 'loading' || (!fontsLoaded && !fontError)) return null;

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
