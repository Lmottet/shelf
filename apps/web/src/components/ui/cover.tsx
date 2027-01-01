import { useLayoutEffect, useRef, useState } from 'react';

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
  // A book's place on a shelf, 2:3. The book stands at its bottom left in the cover's own shape, so
  // nothing is cropped; the sizes of its container are what hold the image in.
  '[container-type:size] relative isolate aspect-[2/3] shrink-0',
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
        // A book's own page, which gives it its width: the type follows it.
        page: 'w-24',
      },
    },
    defaultVariants: { size: 'md' },
  },
);

/** The corners of a book: tighter on the spine side. */
const CORNERS = 'rounded-[3px_6px_6px_3px]';
/** A crease of light along the spine. */
const SPINE =
  "before:pointer-events-none before:absolute before:inset-y-0 before:left-[7%] before:z-10 before:w-0.5 before:bg-linear-to-r before:from-black/20 before:to-white/15 before:content-['']";
/** The cast shadow, and the ring that keeps a dark book apart from a dark page. */
const RAISED = 'shadow-cover dark:ring-1 dark:ring-white/10';

/**
 * A page with no JavaScript cannot take the placeholder away once the image is in, so the book paints
 * the page's colour over what it leaves free, to its right and above. Both strips have no size when the
 * image is broken, which leaves the placeholder showing.
 */
const STATIC_SLOT = '[clip-path:inset(-2px_-2px_-20px_-20px)]';
const STRIPS = "after:absolute after:bottom-0 after:left-full after:h-full after:w-[100cqw] after:bg-background after:content-['']";
const STRIP_ABOVE = 'absolute bottom-full left-0 h-[calc(100cqh+2px)] w-full bg-background';

/** Covers that have loaded since the page was opened: the browser most likely still has them. */
const seenCovers = new Set<string>();

/**
 * A `srcset` rather than a `src`: declaring the image a tenth as dense as the screen makes one smaller
 * than its place scale up, still in its own shape. Spaces and a last comma would end the URL early.
 */
function coverSrcSet(src: string) {
  return `${src.replaceAll(/(?:\s|,$)/g, (character) => encodeURIComponent(character))} 0.1x`;
}

/** Title px per step (see `coverTitleStep`): smaller when the longest word would not fit a line. */
const TITLE_SIZE = {
  xs: ['hidden', 'hidden', 'hidden'],
  sm: ['text-[11px] leading-tight', 'text-[9.5px] leading-tight', 'text-[8px] leading-tight'],
  md: ['text-[13px] leading-tight', 'text-[11px] leading-tight', 'text-[9.5px] leading-tight'],
  lg: ['text-lg leading-snug', 'text-[15px] leading-snug', 'text-[13px] leading-snug'],
  card: ['text-[11px] leading-tight sm:text-[13px]', 'text-[9.5px] leading-tight sm:text-[11px]', 'text-[8px] leading-tight sm:text-[9.5px]'],
  page: ['text-[min(13cqw,1.125rem)] leading-tight', 'text-[min(11cqw,0.9375rem)] leading-tight', 'text-[min(9.5cqw,0.8125rem)] leading-tight'],
  shelf: [
    'text-[13px] leading-tight sm:text-lg sm:leading-snug',
    'text-[11px] leading-tight sm:text-[15px] sm:leading-snug',
    'text-[9.5px] leading-tight sm:text-[13px] sm:leading-snug',
  ],
} as const;

/** The size whose width a size starts at, for how much of a title fits a line. */
const SAME_WIDTH = { xs: 'xs', sm: 'sm', md: 'md', lg: 'lg', shelf: 'md', card: 'sm', page: 'md' } as const;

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
  className,
}: Readonly<{
  title: string;
  author: string | undefined;
  size: NonNullable<CoverProps['size']>;
  isTitleHere: boolean;
  className: string;
}>) {
  return (
    <div
      role={isTitleHere ? 'img' : undefined}
      aria-label={isTitleHere ? title : undefined}
      aria-hidden={!isTitleHere || undefined}
      className={cn('relative isolate flex size-full flex-col justify-between overflow-hidden py-[12%] pr-[8%] pl-[15%] text-cover-ink', className)}
    >
      <span
        aria-hidden
        className={cn('line-clamp-5 font-serif font-semibold break-words', TITLE_SIZE[size][coverTitleStep(title, SAME_WIDTH[size])])}
      >
        {title}
      </span>
      {author && (size === 'md' || size === 'lg' || size === 'shelf' || size === 'page') ? (
        <span aria-hidden className='line-clamp-2 text-[0.625rem] leading-tight font-medium opacity-80'>
          {author}
        </span>
      ) : null}
    </div>
  );
}

interface ImageProps {
  src: string;
  /** Empty while the placeholder under it says the title: a broken image with no alt draws nothing over it. */
  alt: string;
  /** Drawn as the book itself, not held out of sight until it has loaded. */
  isBook: boolean;
  isStatic: boolean;
  /** Loaded before: asked for and painted with the rest of the page. */
  isKnown: boolean;
  /** Loaded before, yet the browser no longer has it at hand. */
  onGone: () => void;
  onLoad: () => void;
  onError: () => void;
}

function Image({ src, alt, isBook, isStatic, isKnown, onGone, onLoad, onError }: Readonly<ImageProps>) {
  const imageRef = useRef<HTMLImageElement>(null);
  const isKnownAtMountRef = useRef(isKnown);
  const onGoneRef = useRef(onGone);
  // Before the first paint: a cover the browser has to fetch again gets its placeholder, not a hole.
  useLayoutEffect(() => {
    const element = imageRef.current;
    if (element && isKnownAtMountRef.current && !(element.complete && element.naturalWidth > 0)) onGoneRef.current();
  }, []);
  return (
    <div className={isBook ? cn('absolute bottom-0 left-0 w-max', SPINE, isStatic && ['bg-background', STRIPS]) : 'absolute inset-0 opacity-0'}>
      <img
        ref={imageRef}
        srcSet={coverSrcSet(src)}
        alt={alt}
        loading={isKnown ? 'eager' : 'lazy'}
        decoding={isKnown ? 'sync' : 'async'}
        onLoad={onLoad}
        onError={onError}
        className={isBook ? cn('max-h-[100cqh] max-w-[100cqw]', CORNERS, RAISED) : 'size-full'}
      />
      {isStatic ? <span aria-hidden className={STRIP_ABOVE} /> : null}
    </div>
  );
}

/** A book cover, or a typeset placeholder when there is none (the normal case, not an edge case). */
function Cover({ title, author, src, seed = title, isStatic = false, size = 'md', className }: Readonly<CoverProps>) {
  const [failed, setFailed] = useState<string | null>(null);
  const [loaded, setLoaded] = useState<string | null>(null);
  const hasImage = !!src && failed !== src;
  const isKnown = !!src && seenCovers.has(src);
  // The address of a known cover the browser turned out not to have at hand.
  const [gone, setGone] = useState<string | null>(null);
  // Until the image is in, the placeholder stands under it: a slow cover is never an empty box.
  const isShown = !isStatic && hasImage && (loaded === src || (isKnown && gone !== src));
  // While an image is coming, its own alt text says the title; a static page leaves it to the placeholder.
  const isTitleHere = isStatic || !hasImage;

  return (
    <div data-slot='cover' className={cn(coverVariants({ size }), isStatic && hasImage && STATIC_SLOT, className)}>
      {isShown ? null : (
        <Placeholder
          title={title}
          author={author}
          size={size}
          isTitleHere={isTitleHere}
          // A static page's image lies over this one: a shadow here would show around a smaller book.
          className={cn(CORNERS, SPINE, TONE[coverTone(seed)], !(isStatic && hasImage) && RAISED)}
        />
      )}
      {hasImage ? (
        <Image
          key={src}
          src={src}
          alt={isTitleHere ? '' : title}
          isBook={isStatic || isShown}
          isStatic={isStatic}
          isKnown={isKnown}
          onGone={() => {
            setGone(src);
          }}
          onLoad={() => {
            seenCovers.add(src);
            setLoaded(src);
          }}
          onError={() => {
            seenCovers.delete(src);
            setFailed(src);
          }}
        />
      ) : null}
    </div>
  );
}

export { Cover, coverVariants };
