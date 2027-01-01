import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { Button } from './button';
import { Input } from './input';
import { NativeSelect } from './native-select';

/** jsdom lays nothing out: the class is what makes a control 44 px under a finger. */
describe('a control under a finger', () => {
  it('is 44 px high without being asked', () => {
    render(
      <>
        <Button>Save</Button>
        <Input aria-label='Name' />
        <NativeSelect aria-label='Sort' />
      </>,
    );
    expect(screen.getByRole('button')).toHaveClass('pointer-coarse:min-h-11');
    expect(screen.getByRole('textbox')).toHaveClass('pointer-coarse:min-h-11');
    expect(screen.getByRole('combobox')).toHaveClass('pointer-coarse:min-h-11');
  });

  it('has text large enough that iOS does not zoom on it', () => {
    render(
      <>
        <Input aria-label='Name' />
        <NativeSelect aria-label='Sort' />
      </>,
    );
    expect(screen.getByRole('textbox')).toHaveClass('pointer-coarse:text-base');
    expect(screen.getByRole('combobox')).toHaveClass('pointer-coarse:text-base');
  });

  it('is as wide as it is high when it is only an icon', () => {
    render(
      <Button size='icon-sm' aria-label='Remove'>
        ×
      </Button>,
    );
    expect(screen.getByRole('button')).toHaveClass('pointer-coarse:min-w-11');
  });
});
