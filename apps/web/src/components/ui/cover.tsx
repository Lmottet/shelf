import { useState } from 'react';

import { cva, type VariantProps } from 'class-variance-authority';

import { coverTitleStep, coverTone, type CoverTone } from '@shelf/shared';

import { cn } from '@/utils/cn';

const TONE: Record<CoverTone, string> = {
  1: 'bg-cover-1',
  2: 'bg-cover-2',
  3: 'bg-cover-3',
  4: 'bg-cover-4',
  5: 'bg-cover-5',
  6: 'bg-cover-6',
};

const coverVariants = cva(
  // A book standing on a shelf: 2:3, cast shadow, a crease of light along the spine (::before).
  "relative isolate aspect-[2/3] shrink-0 overflow-hidden rounded-[3px_6px_6px_3px] shadow-cover before:pointer-events-none before:absolute before:inset-y-0 before:left-[7%] before:z-10 before:w-0.5 before:bg-linear-to-r before:from-black/20 before:to-white/15 before:content-[''] dark:ring-1 dark:ring-white/10",
  {
    variants: {
      size: {
        xs: 'w-10',
        sm: 'w-16',
        md: 'w-24',
        lg: 'w-36',
        // A library's shelves: small enough for three across a phone.
        shelf: 'w-24 sm:w-36',
        // Beside a book's facts: narrow on a phone.
        card: 'w-16 sm:w-24',
      },
    },
    defaultVariants: { size: 'md' },
  },
);

/** Title px per step (see `coverTitleStep`): smaller when the longest word would not fit a line. */
const TITLE_SIZE = {
  xs: ['hidden', 'hidden', 'hidden'],
  sm: ['text-[11px] leading-tight', 'text-[9.5px] leading-tight', 'text-[8px] leading-tight'],
  md: ['text-[13px] leading-tight', 'text-[11px] leading-tight', 'text-[9.5px] leading-tight'],
  lg: ['text-lg leading-snug', 'text-[15px] leading-snug', 'text-[13px] leading-snug'],
  card: ['text-[11px] leading-tight sm:text-[13px]', 'text-[9.5px] leading-tight sm:text-[11px]', 'text-[8px] leading-tight sm:text-[9.5px]'],
  shelf: [
    'text-[13px] leading-tight sm:text-lg sm:leading-snug',
    'text-[11px] leading-tight sm:text-[15px] sm:leading-snug',
    'text-[9.5px] leading-tight sm:text-[13px] sm:leading-snug',
  ],
} as const;

/** The size whose width a size starts at, for how much of a title fits a line. */
const SAME_WIDTH = { xs: 'xs', sm: 'sm', md: 'md', lg: 'lg', shelf: 'md', card: 'sm' } as const;

interface CoverProps {
  /** The book's title: the image's alt text, and what a placeholder shows. */
  title: string;
  /** Shown on a placeholder from `md` up. */
  author?: string;
  /** A third-party URL, often missing or broken: a placeholder stands in either way. */
  src?: string | null;
  /** Keeps a placeholder's colour stable for this book (an Edition's id or ISBN). Defaults to the title. */
  seed?: string;
  /** For a page that runs no JavaScript: the image lies over the placeholder, with no load or error to wait for. */
  isStatic?: boolean;
  size?: NonNullable<VariantProps<typeof coverVariants>['size']>;
  className?: string;
}

/** The typeset stand-in for a missing cover, or one not in yet. */
function Placeholder({
  title,
  author,
  size,
  isTitleHere,
}: Readonly<{ title: string; author: string | undefined; size: NonNullable<CoverProps['size']>; isTitleHere: boolean }>) {
  return (
    <div
      role={isTitleHere ? 'img' : undefined}
      aria-label={isTitleHere ? title : undefined}
      aria-hidden={!isTitleHere || undefined}
      className='flex size-full flex-col justify-between py-[12%] pr-[8%] pl-[15%] text-cover-ink'
    >
      <span
        aria-hidden
        className={cn('line-clamp-5 font-serif font-semibold break-words', TITLE_SIZE[size][coverTitleStep(title, SAME_WIDTH[size])])}
      >
        {title}
      </span>
      {author && (size === 'md' || size === 'lg' || size === 'shelf') ? (
        <span aria-hidden className='line-clamp-2 text-[0.625rem] leading-tight font-medium opacity-80'>
          {author}
        </span>
      ) : null}
    </div>
  );
}

/** A book cover, or a typeset placeholder when there is none (the normal case, not an edge case). */
function Cover({ title, author, src, seed = title, isStatic = false, size = 'md', className }: Readonly<CoverProps>) {
  const [failed, setFailed] = useState<string | null>(null);
  const [loaded, setLoaded] = useState<string | null>(null);
  const hasImage = !!src && failed !== src;
  // Until the image is in, the placeholder stands under it: a slow cover is never an empty box.
  const isShown = !isStatic && hasImage && loaded === src;
  // While an image is coming, its own alt text says the title; a static page leaves it to the placeholder.
  const isTitleHere = isStatic || !hasImage;

  return (
    <div data-slot='cover' className={cn(coverVariants({ size }), !isShown && TONE[coverTone(seed)], className)}>
      {hasImage ? (
        <img
          src={src}
          // A broken image with no alt draws nothing over the placeholder.
          alt={isTitleHere ? '' : title}
          loading='lazy'
          decoding='async'
          onLoad={() => {
            setLoaded(src);
          }}
          onError={() => {
            setFailed(src);
          }}
          className={cn('size-full object-cover', !isShown && ['absolute inset-0', !isStatic && 'opacity-0'])}
        />
      ) : null}
      {isShown ? null : <Placeholder title={title} author={author} size={size} isTitleHere={isTitleHere} />}
    </div>
  );
}

export { Cover, coverVariants };
