// TS 6 checks side-effect imports; Metro (uniwind) handles the stylesheet.
declare module '*.css';

// Vitest (Vite) reads a file's text with `?raw`; only tests use it, never the app bundle.
declare module '*?raw' {
  const content: string;
  export default content;
}
