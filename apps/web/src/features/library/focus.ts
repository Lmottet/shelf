/** The id of a book's title on its shelf, where focus goes when the button pressed is gone. */
export const bookTitleId = (itemId: string) => `book-${itemId}`;

export function focusBook(itemId: string) {
  document.querySelector<HTMLElement>(`#${bookTitleId(itemId)}`)?.focus();
}
