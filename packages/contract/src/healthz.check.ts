// Type-level proof that the generated client calls /healthz.
import { healthz } from './index';

export async function check() {
  const r = await healthz();
  if (r.status === 200) {
    const status: string = r.data.status;
    const sha: string = r.data.sha;
    void status;
    void sha;
  } else {
    const code: string = r.data.code;
    void code;
  }
}
