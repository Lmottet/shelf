/**
 * Where every dialog sits: centred, but under a finger near the top, clear of the keyboard a field
 * in it brings up. It is never taller than the screen, and scrolls instead. The width is each
 * dialog’s own.
 */
export const dialogPlacement =
  'fixed top-[50%] left-[50%] z-50 max-h-[calc(100dvh-2rem)] translate-x-[-50%] translate-y-[-50%] overflow-y-auto pointer-coarse:top-4 pointer-coarse:translate-y-0';
