import '@/features/crash/i18n';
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
import { Stack, useSegments } from 'expo-router';
import { StatusBar } from 'expo-status-bar';

import { CrashScreen } from '@/features/crash/CrashScreen';
import { connectApi } from '@/libs/api';
// First: a missing or invalid configuration fails here, at startup, naming the variable.
import { env } from '@/libs/config';
import { useAppLanguage } from '@/libs/i18n';
import { queryClient } from '@/libs/query-client';
// Starts error reports, before anything else of the app can fail.
import { reporting } from '@/libs/report';
import { bootstrap, useSession } from '@/libs/session';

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

/** Any screen that throws while drawing: expo-router shows this in place of the app. */
export const ErrorBoundary = CrashScreen;

export default function RootLayout() {
  // During render, not in an effect: a screen that crashes as it first draws is already named.
  reporting.route(useSegments());
  useAppLanguage();
  const status = useSession((s) => s.status);
  // A font that fails to load is not fatal: the system face stands in.
  const [fontsLoaded, fontError] = useFonts(FONTS);

  useEffect(() => {
    void bootstrap();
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
