---
status: accepted
---

# Blog images are the one thing Shelf hosts, in Cloudflare R2

**Context**: Shelf hosts no images. Edition covers are third-party URLs, and a missing cover is a normal case. The Admins want to put their own Canva-made Poster, and other images, in Blog Posts. Canva has no stable, hotlinkable image URL, so a Poster has to be exported and hosted somewhere. The stack must stay at $0/month, and the API accepts request bodies of at most 1 MiB.

**Decision**: Images that an Admin uploads for a Blog Post (its Poster and inline images) are stored in a Cloudflare R2 bucket. The API signs a short-lived presigned `PUT` (PNG, JPEG or WebP, about 5 MB at most), the browser uploads straight to R2, and the API confirms the object with a HEAD request before recording it. The API reads the confirmed file to check that it really is of that type, and records its width and height. Each image belongs to one Blog Post and is deleted with it. A save of the Post sweeps the uploads never confirmed, and the images nothing in the Post has used for 30 days: an image taken out of a text can be put back, and a page read from a cache still finds it. The database stores object keys. Public URLs are built from configuration: an `img.` custom domain in production, `r2.dev` only for local and dev. Everything else stays third-party: Edition covers, and anything a User adds.

**Why**: R2's free tier (10 GB, no egress fees) keeps the stack at $0. Admins upload only a few images. External image URLs would put the public face of the site at the mercy of whatever host the Admin picked. Presigned uploads keep the bytes off Render's free instance and leave the API's 1 MiB body limit in place.

## Considered Options

- **A Poster URL hosted wherever the Admin likes.** Rejected: the links rot or get blocked, on the most visible pages of the site.
- **Embedding the Canva design as an iframe.** Rejected: heavy, needs a looser CSP, and bad for SEO.
- **Uploads through the API, or images in Postgres.** Rejected: pushes bytes through Render's free instance, and Neon Free has 0.5 GB of storage.

**Consequences**: The stack gains a second Cloudflare product, a bucket, credentials, and a CORS rule for the web origin. Backups do not cover R2. Losing the bucket loses blog images, which an Admin can upload again. Images are served from `img.hexbound.page`. Deleting a Post can leave behind an upload that was still in flight, since its signed URL stays valid for 10 minutes, and nothing removes that object. This is accepted: it takes an Admin deleting a Post while uploading to it, and costs at most 5 MiB an upload.
