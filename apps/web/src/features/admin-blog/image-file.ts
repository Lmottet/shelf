import { ApiError } from '@shelf/shared';

export const IMAGE_TYPES = ['image/png', 'image/jpeg', 'image/webp'];
const MAX_BYTES = 5 * 1024 * 1024;

/** What the API would refuse, told before anything is sent. */
export function refusalOf(file: File): 'image.type' | 'image.size' | null {
  if (!IMAGE_TYPES.includes(file.type)) return 'image.type';
  return file.size > MAX_BYTES ? 'image.size' : null;
}

/** The API says why it refused; what failed on the way to storage only says that it failed. */
export const isStorageRefusal = (error: Error) => !(error instanceof ApiError);

export const imageFileOf = (files: FileList | null | undefined) => [...(files ?? [])].find((file) => file.type.startsWith('image/'));
