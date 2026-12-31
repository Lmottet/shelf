import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { Button } from './button';
import { Input } from './input';
import { NativeSelect } from './native-select';

/** jsdom lays nothing out: the class is what makes a control 44 px on a phone. */
describe('a control sized for touch', () => {
  it('is taller on a phone', () => {
    render(
      <>
        <Button isTouchSized>Save</Button>
        <Input aria-label='Name' isTouchSized />
        <NativeSelect aria-label='Sort' isTouchSized />
      </>,
    );
    expect(screen.getByRole('button')).toHaveClass('max-sm:h-11');
    expect(screen.getByRole('textbox')).toHaveClass('max-sm:h-11');
    expect(screen.getByRole('combobox')).toHaveClass('max-sm:h-11');
  });

  it('is wider too when it is only an icon', () => {
    render(
      <Button size='icon-sm' isTouchSized aria-label='Remove'>
        ×
      </Button>,
    );
    expect(screen.getByRole('button')).toHaveClass('max-sm:size-11');
  });
});
