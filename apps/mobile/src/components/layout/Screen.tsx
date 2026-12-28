import type { ReactNode } from 'react';

import { View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import { cn } from '@/utils/cn';

/** A full-screen page on the theme's background, inside the safe area. */
export function Screen({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <SafeAreaView className='flex-1 bg-background'>
      <View className={cn('flex-1 gap-4 p-6', className)}>{children}</View>
    </SafeAreaView>
  );
}
