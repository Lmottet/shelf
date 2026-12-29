const sortKey = (list: string) => `shelf.sort.${list}`;

/** The sort last picked on this list, if this browser kept it. */
export function rememberedSort<Sort extends string>(list: string, sorts: readonly Sort[]): Sort | undefined {
  try {
    const stored = localStorage.getItem(sortKey(list));
    return sorts.find((sort) => sort === stored);
  } catch {
    return undefined;
  }
}

export function rememberSort(list: string, sort: string) {
  try {
    localStorage.setItem(sortKey(list), sort);
  } catch {
    // Storage refused: the sort lasts as long as the address holds it.
  }
}
