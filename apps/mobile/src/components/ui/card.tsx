import * as React from 'react';

import { View } from 'react-native';

import { Text, TextClassContext } from '@/components/ui/text';
import { cn } from '@/utils/cn';

/**
 * A sheet of card stock on the paper ground, the web app's `Card` for the phone. One level only:
 * a card is never nested in another card; group inside one with spacing or a divider.
 */
function Card({ className, ...props }: React.ComponentProps<typeof View>) {
  return (
    <TextClassContext.Provider value='text-card-foreground'>
      <View className={cn('gap-4 rounded-2xl border border-border bg-card p-4 shadow-sm shadow-black/5', className)} {...props} />
    </TextClassContext.Provider>
  );
}

function CardTitle({ className, ...props }: React.ComponentProps<typeof Text>) {
  return <Text role='heading' aria-level={3} className={cn('font-sans-semibold text-base leading-snug', className)} {...props} />;
}

function CardDescription({ className, ...props }: React.ComponentProps<typeof Text>) {
  return <Text className={cn('text-sm leading-5 text-muted-foreground', className)} {...props} />;
}

export { Card, CardDescription, CardTitle };
