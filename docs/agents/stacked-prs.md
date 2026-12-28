# Stacked pull requests

Each branch starts from the one below and its pull request targets that branch. `gh stack` is an extension (`gh extension install github/gh-stack`). `gh stack link <pr> <pr>...` creates the stack; `gh stack link <stack> <pr>` adds to it.

## Catching up with `main`

GitHub merges a stack only when its history is linear, so update it by rebasing:

1. Tag each branch head first. Tags stay put; `--update-refs` moves every branch in the range, backups included.
2. From the top branch: `git fetch origin main && git rebase --update-refs origin/main`.
3. Where `main` moved or split files the stack changed, carry the changes over, then check that every test name from `main` and from the old branches is still there.
4. Push all branches at once, naming each one (with none named, only the current branch goes): `git push --atomic --force-with-lease origin <branch1> <branch2>`. Then let CI check each level.

## Pull request descriptions

A closing keyword before an issue number (`Close #41`, `Fixes #41`) closes that issue on merge, inside a checklist too. For an issue that must stay open, write `Part of #41`.

## Merging

`gh stack merge <stack> --squash --yes` merges the whole stack at once: one commit per pull request, one Deploy.
