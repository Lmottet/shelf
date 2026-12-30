import ts from 'typescript';
import { describe, expect, it } from 'vitest';

// Read from the sources, so that a query or a change no page test reaches is held to it too.
const sources = import.meta.glob<string>(['../**/*.{ts,tsx}', '!../**/*.test.*', '!../test/**'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

/** `@shelf/shared` builds these without a declaration, which is the web app's own. */
const isSharedOptions = (node: ts.Node): boolean => ts.isCallExpression(node) && /(QueryOptions|\.options)$/.test(node.expression.getText());

const hasProperty = (object: ts.ObjectLiteralExpression, name: string) => object.properties.some((property) => property.name?.getText() === name);

/** Whether this is a query or a change that declares nothing. */
function isUndeclared(node: ts.Node): boolean {
  if (ts.isObjectLiteralExpression(node)) return (hasProperty(node, 'queryFn') || hasProperty(node, 'mutationFn')) && !hasProperty(node, 'meta');
  if (!isSharedOptions(node)) return false;
  const spread = node.parent;
  return !(ts.isSpreadAssignment(spread) && hasProperty(spread.parent, 'meta'));
}

/** Every `file:line` of a source where a query or a change declares nothing. */
function undeclared(file: string, text: string): string[] {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  const found: string[] = [];
  const visit = (node: ts.Node) => {
    if (isUndeclared(node)) found.push(`${file}:${source.getLineAndCharacterOfPosition(node.getStart()).line + 1}`);
    ts.forEachChild(node, visit);
  };
  visit(source);
  return found;
}

describe('every query and change', () => {
  it.each([
    ['a query', 'useQuery({ queryKey, queryFn });'],
    ['a change', 'useMutation({ mutationFn });'],
    ['shared options passed as they are', 'useQuery(guildsQueryOptions(fetch));'],
    ['shared options spread without one', 'useQuery({ ...songList.options(fetch), select });'],
  ])('is caught when it is %s', (_, text) => {
    expect(undeclared('made-up.ts', text)).toEqual(['made-up.ts:1']);
  });

  it('declares its subjects', () => {
    expect(Object.keys(sources).length).toBeGreaterThan(100);
    expect(Object.entries(sources).flatMap(([file, text]) => undeclared(file, text))).toEqual([]);
  });
});
