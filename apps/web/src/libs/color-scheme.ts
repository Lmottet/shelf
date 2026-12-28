type SchemeQuery = Pick<MediaQueryList, 'matches' | 'addEventListener'>;

/**
 * Keeps the `.dark` class on the root element in step with the system's colour scheme (index.html
 * sets it before first paint), for the life of the page.
 */
export function followColorScheme({
  root = document.documentElement,
  query = matchMedia('(prefers-color-scheme: dark)'),
}: { root?: HTMLElement; query?: SchemeQuery } = {}): void {
  const sync = () => {
    root.classList.toggle('dark', query.matches);
  };
  sync();
  query.addEventListener('change', sync);
}
