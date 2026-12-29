---
version: 1
slug: 'src-features-profile-profilepage-tsx'
primary_target: 'src/features/profile/ProfilePage.tsx'
related_targets: ['src/features/auth/LoginPage.tsx', 'src/features/display-name/DisplayNameStep.tsx']
---

# Sign-in, display name and Profile (issue #428)

Mode: operate. Audience: an invited person signing in for the first time, and a member changing their name or language or signing a device out.
Source of behaviour: docs/pages/login.md, display-name.md, profile.md, shared.md. Frame: #417.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers, no toasts.

## Decided with the maintainer (2026-12-29)

- The three pages already existed: they are extended, with no new direction.
- Each takes the large serif page title. Sign-in and the name step stay one narrow centred column.
- Profile is one column of about 36rem, sections under headings with a rule between them, no cards.
- "Sign out everywhere" is an outline button, not destructive: nothing is lost.
- The name step has a slim header: "Hexbound", the language, and an account menu that only signs out.
