/** The placeholder cover tones, `--cover-1` to `--cover-6` in tokens.css. */
export const COVER_TONES = [1, 2, 3, 4, 5, 6] as const;

export type CoverTone = (typeof COVER_TONES)[number];

/**
 * The tone of a placeholder cover, picked from a stable seed (an Edition's id or ISBN), so the
 * same book keeps the same colour on every screen and on both apps. A missing cover is the
 * normal case: covers are third-party URLs, often absent.
 */
export function coverTone(seed: string): CoverTone {
  // FNV-1a: tiny, stable across platforms, and spreads similar ISBNs apart.
  let hash = 0x81_1c_9d_c5;
  for (let i = 0; i < seed.length; i++) {
    hash ^= seed.codePointAt(i) ?? 0;
    hash = Math.imul(hash, 0x01_00_01_93);
  }
  return COVER_TONES[(hash >>> 0) % COVER_TONES.length] ?? 1;
}

/** The placeholder cover sizes both apps draw. */
export type CoverSize = 'xs' | 'sm' | 'md' | 'lg';

/**
 * Longest word (in characters) that fits one line at full title size and one step smaller, per
 * cover size. Derived from Playfair Display 600 averaging 0.6em a character (measured in the
 * browser): floor(text box width / (title px × 0.6)). Title px per step, as both apps set them:
 * sm 11 / 9.5 / 8, md 13 / 11 / 9.5, lg 18 / 15 / 13; text box = 77% of the cover's width.
 */
const FITS: Record<CoverSize, readonly [number, number]> = { xs: [0, 0], sm: [7, 8], md: [9, 11], lg: [10, 12] };

/**
 * How many steps smaller a placeholder's title must be set so its longest word fits on one line
 * (0, 1 or 2): a cover is narrow, and breaking "Middlemarch" into "Middlemar / ch" reads as a typo.
 * A word too long even at step 2 still wraps, as a last resort.
 */
export function coverTitleStep(title: string, size: CoverSize): 0 | 1 | 2 {
  const longest = Math.max(
    0,
    ...title
      .normalize('NFC')
      .split(/\s+/u)
      .map((word) => word.length),
  );
  const [full, smaller] = FITS[size];
  if (longest <= full) return 0;
  return longest <= smaller ? 1 : 2;
}
