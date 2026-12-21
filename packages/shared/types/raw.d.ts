// Vite (and so Vitest) imports a file's text with the `?raw` suffix. Tests use it to read
// tokens.css without Node's fs, which this platform-neutral package has no types for.
declare module '*?raw' {
  const text: string;
  export default text;
}
