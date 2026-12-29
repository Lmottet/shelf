import type { MessageKey } from './message-key';

/** What one Discord message holds, in characters. */
export const MESSAGE_CHARS = 2000;

/**
 * The rule of a typed text, as the API applies it: trimmed, not blank, at most `max` characters
 * (code points, so an emoji is one). Answers true, or the key of what is wrong.
 */
export function textRule<Required extends MessageKey, TooLong extends MessageKey>(max: number, keys: { required: Required; tooLong: TooLong }) {
  return (value: string): true | Required | TooLong => {
    const length = Array.from(value.trim()).length;
    const refusal = length === 0 ? keys.required : keys.tooLong;
    return (length > 0 && length <= max) || refusal;
  };
}
