import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { AlertDialog, AlertDialogContent, AlertDialogDescription, AlertDialogTitle } from './alert-dialog';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from './dialog';

/** jsdom lays nothing out: the classes are what keeps a dialog clear of the keyboard. */
const placed = ['max-h-[calc(100dvh-2rem)]', 'overflow-y-auto', 'pointer-coarse:top-4', 'pointer-coarse:translate-y-0'];

describe('where a dialog sits', () => {
  it('is near the top under a finger, and never taller than the screen', () => {
    render(
      <Dialog open>
        <DialogContent>
          <DialogTitle>Rename</DialogTitle>
          <DialogDescription>A field</DialogDescription>
        </DialogContent>
      </Dialog>,
    );
    expect(screen.getByRole('dialog')).toHaveClass(...placed);
  });

  it('is the same for a confirm dialog', () => {
    render(
      <AlertDialog open>
        <AlertDialogContent>
          <AlertDialogTitle>Delete?</AlertDialogTitle>
          <AlertDialogDescription>For good</AlertDialogDescription>
        </AlertDialogContent>
      </AlertDialog>,
    );
    expect(screen.getByRole('alertdialog')).toHaveClass(...placed);
  });
});
