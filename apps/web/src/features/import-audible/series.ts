// The Series a recording is in, as the export writes them: `asin:…,title:…` one after another.

export interface SeriesPlace {
  name: string;
  /** Proposed from the title; empty when unsure, since two books at one position are the same tome. */
  position: string;
}

const NUMBERS = ['one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve'];
const NUMBERED = new RegExp(String.raw`\b(?:book|number|vol\.?)\s*(\d+(?:\.\d{1,2})?|${NUMBERS.join('|')})\b`, 'i');
const MOST = 10;

const plain = (text: string) =>
  text
    .toLowerCase()
    .replace(/^the /, '')
    .replace(/ (series|trilogy)$/, '')
    .trim();

function names(written: string): string[] {
  return written === '' || written === 'Not Available'
    ? []
    : written
        .split(/,(?=asin:)/)
        .map(
          (pair) =>
            /^asin:[^,]*,title:(.*)$/s
              .exec(pair)?.[1]
              ?.replace(/ \(Unabridged\)$/, '')
              .trim() ?? '',
        )
        .filter((name) => name !== '')
        .slice(0, MOST);
}

/** "Series: Sub-series, Book One" numbers the sub-series. */
function isOfSubSeries(before: string, name: string) {
  const at = before.indexOf(plain(name));
  return at !== -1 && /(:| - )\s*\p{L}/u.test(before.slice(at + plain(name).length));
}

// "(Inheritance, Book 2)" or ", Book 2" closing a title.
const CLOSING = /(?: \([^()]{0,100}\bbook (\d{1,4})\)|, book (\d{1,4}))$/i;

/** The title without the number that one of its Series already says. */
export function withoutNumber(title: string, places: readonly SeriesPlace[]) {
  const match = CLOSING.exec(title);
  const number = match?.[1] ?? match?.[2];
  return match && places.some((place) => place.position === number) ? title.slice(0, match.index) : title;
}

/** The Series of a book, the number in its subtitle or title given to the one it is of. */
export function seriesOf(written: string, subtitle: string, title: string): SeriesPlace[] {
  const all = names(written);
  const text = [subtitle, title].find((candidate) => NUMBERED.test(candidate)) ?? '';
  const match = NUMBERED.exec(text);
  const said = match?.[1]?.toLowerCase() ?? '';
  const number = NUMBERS.includes(said) ? String(NUMBERS.indexOf(said) + 1) : said;
  const before = text.slice(0, match?.index ?? 0).toLowerCase();
  const named = all.filter((name) => before.includes(plain(name)));
  const [only, ...others] = all.length === 1 ? all : named;
  const placed = others.length === 0 ? only : undefined;
  return all.map((name) => ({ name, position: name === placed && !isOfSubSeries(before, name) ? number : '' }));
}
