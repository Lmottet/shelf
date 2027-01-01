import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import { ListToolbar, SortMenu } from './ListToolbar';

const sorts = ['newest', 'oldest'] as const;

function toolbar(sort: (typeof sorts)[number]) {
  return (
    <ListToolbar>
      <SortMenu label='Sort:' sort={sort} sorts={sorts} byDefault='newest' name={(one) => `${one} first`} onSort={vi.fn()} />
    </ListToolbar>
  );
}

/** On a phone the sort is an icon: the line under the controls is what says which one is on. */
describe('the sort of a list', () => {
  it('is named under the controls when it is not the default', () => {
    const { container } = render(toolbar('oldest'));
    // Hidden from readers, who have it on the button.
    expect(container.querySelector('p')).toHaveTextContent('Sort: oldest first');
    expect(container.querySelector('p')).toHaveClass('sm:hidden');
  });

  it('is not repeated when it is the default', () => {
    const { container } = render(toolbar('newest'));
    expect(container.querySelector('p')).toBeNull();
    expect(screen.getByRole('button')).toHaveTextContent('Sort: newest first');
  });
});
