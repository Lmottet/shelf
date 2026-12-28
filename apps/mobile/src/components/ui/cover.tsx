import { useState } from 'react';

import { Image, View } from 'react-native';

import { coverTitleStep, coverTone, type CoverTone } from '@shelf/shared';

import { Text } from '@/components/ui/text';
import { cn } from '@/utils/cn';

const TONE: Record<CoverTone, string> = {
  1: 'bg-cover-1',
  2: 'bg-cover-2',
  3: 'bg-cover-3',
  4: 'bg-cover-4',
  5: 'bg-cover-5',
  6: 'bg-cover-6',
};

/** Title px per step (see `coverTitleStep`): smaller when the longest word would not fit a line. */
const SIZE = {
  xs: { box: 'w-10', title: ['', '', ''], lines: 0 },
  sm: { box: 'w-16', title: ['text-[11px] leading-[13px]', 'text-[9.5px] leading-[12px]', 'text-[8px] leading-[10px]'], lines: 4 },
  md: { box: 'w-24', title: ['text-[13px] leading-4', 'text-[11px] leading-[14px]', 'text-[9.5px] leading-3'], lines: 5 },
  lg: { box: 'w-36', title: ['text-lg leading-6', 'text-[15px] leading-5', 'text-[13px] leading-4'], lines: 5 },
} as const;

interface CoverProps {
  /** The book's title: the accessible label, and what a placeholder shows. */
  title: string;
  /** Shown on a placeholder from `md` up. */
  author?: string;
  /** A third-party URL, often missing or broken: a placeholder stands in either way. */
  src?: string | null;
  /** Keeps a placeholder's colour stable for this book (an Edition's id or ISBN). Defaults to the title. */
  seed?: string;
  size?: keyof typeof SIZE;
  className?: string;
}

/** A book cover, or a typeset placeholder when there is none (the normal case), the web app's `Cover` for the phone. */
export function Cover({ title, author, src, seed = title, size = 'md', className }: Readonly<CoverProps>) {
  const [failed, setFailed] = useState<string | null>(null);
  const hasImage = !!src && failed !== src;
  const s = SIZE[size];

  return (
    <View
      role='img'
      aria-label={title}
      className={cn(
        'aspect-[2/3] overflow-hidden rounded-r-md rounded-l-sm shadow-md shadow-black/25',
        s.box,
        !hasImage && TONE[coverTone(seed)],
        className,
      )}
    >
      {hasImage ? (
        <Image
          source={{ uri: src }}
          onError={() => {
            setFailed(src);
          }}
          resizeMode='cover'
          className='size-full'
          accessibilityIgnoresInvertColors
        />
      ) : (
        <View
          className='flex-1 justify-between py-[12%] pr-[8%] pl-[15%]'
          importantForAccessibility='no-hide-descendants'
          accessibilityElementsHidden
        >
          {s.lines > 0 ? (
            <Text numberOfLines={s.lines} className={cn('font-serif text-cover-ink', s.title[coverTitleStep(title, size)])}>
              {title}
            </Text>
          ) : null}
          {author && (size === 'md' || size === 'lg') ? (
            <Text numberOfLines={2} className='font-sans-medium text-[10px] leading-3 text-cover-ink opacity-80'>
              {author}
            </Text>
          ) : null}
        </View>
      )}
      {/* The crease of light along the spine. */}
      <View className='absolute inset-y-0 left-[7%] w-0.5 bg-black/15' />
    </View>
  );
}
