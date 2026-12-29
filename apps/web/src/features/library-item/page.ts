/** What a Library Item's actions tell the page showing it, which alone knows what stands around it. */
export interface ActingPage {
  /** Something is about to change the book: keep it where it is. */
  keepInPlace: () => void;
  /** The button pressed is gone: give focus to something of this book's. */
  takeFocus: () => void;
}
