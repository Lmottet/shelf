/** Storage refused the file. It names no address: the upload's URL is signed, and is a secret. */
export class UploadError extends Error {
  readonly status: number;

  constructor(status: number) {
    super('image upload refused');
    this.name = 'UploadError';
    this.status = status;
  }
}

/** Sends a file straight to storage, with the signed URL and headers the API answered (ADR 0005). */
export async function putFile(url: string, headers: Record<string, string>, file: Blob): Promise<void> {
  // Its bytes rather than the `Blob`: the same request, which the tests' fetch can also read.
  const response = await fetch(url, { method: 'PUT', headers, body: await file.arrayBuffer(), credentials: 'omit' });
  if (!response.ok) throw new UploadError(response.status);
}
