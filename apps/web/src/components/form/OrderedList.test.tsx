import { useState } from 'react';

import { render, screen } from '@testing-library/react';
import { userEvent } from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import { OrderedList } from './OrderedList';

const labels = (name: string) => ({ up: `${name} up`, down: `${name} down`, remove: `${name} out` });
const same = (name: string) => name;

function Books({ onRemoved = vi.fn() }: Readonly<{ onRemoved?: () => void }>) {
  const [books, setBooks] = useState(['Dune', 'Emma', 'Ulysses']);
  return (
    <OrderedList aria-label='Books' items={books} onChange={setBooks} keyOf={same} labels={labels} onRemoved={onRemoved}>
      {(book) => <span>{book}</span>}
    </OrderedList>
  );
}

const rows = () => screen.getAllByRole('listitem').map((row) => row.textContent);

describe('an ordered list', () => {
  it('moves a row, and keeps the focus on the button pressed', async () => {
    const user = userEvent.setup();
    render(<Books />);

    await user.click(screen.getByRole('button', { name: 'Dune down' }));

    expect(rows()).toEqual(['1Emma', '2Dune', '3Ulysses']);
    expect(screen.getByRole('button', { name: 'Dune down' })).toHaveFocus();
  });

  it('leaves an end row where it is, its button still in reach', async () => {
    const user = userEvent.setup();
    render(<Books />);
    const up = screen.getByRole('button', { name: 'Dune up' });

    await user.click(up);

    expect(rows()).toEqual(['1Dune', '2Emma', '3Ulysses']);
    expect(up).toHaveAttribute('aria-disabled', 'true');
    expect(up).toBeEnabled();
  });

  it('removes a row and says so, for the focus to be put elsewhere', async () => {
    const user = userEvent.setup();
    const onRemoved = vi.fn();
    render(<Books onRemoved={onRemoved} />);

    await user.click(screen.getByRole('button', { name: 'Emma out' }));

    expect(rows()).toEqual(['1Dune', '2Ulysses']);
    expect(onRemoved).toHaveBeenCalledOnce();
  });
});
