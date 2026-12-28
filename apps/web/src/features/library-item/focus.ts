/** The id of a book's title in its list, where focus goes when the button pressed is gone. */
export const bookTitleId = (itemId: string) => `book-${itemId}`;

export function focusBook(itemId: string) {
  document.querySelector<HTMLElement>(`#${bookTitleId(itemId)}`)?.focus();
}
