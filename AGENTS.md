# Working in this repo

This file is the same in every repo; change it in spodeian-core's `shared/` folder.

## Commands

```bash
git config core.hooksPath .githooks      # once per clone
bash tools/local-ci.sh --quick           # checks the changed crates and what depends on them
bash tools/local-ci.sh --quick --with "step name"   # plus a slow step your change needs
bash tools/merge.sh <PR>                 # the only way to merge a pull request, into `dev` only
bash tools/local-ci.sh                   # everything; what `main` requires
```

`tools/release.sh` takes `dev` to `main`. Only the owner runs it.

Commit before you check. Committed work is checked in `_worktrees/<repo>--local-ci`, which stays built,
so it is much faster than a first build in a new worktree, and you can keep editing meanwhile.
Don't work in that folder: the script discards any change made there.

## Rules

- **Branch** off `dev` (off `main` where there is no `dev`), in your own worktree. Pull requests go
  back to the branch you started from; one into `main` is merged by the owner. Never push
  to `dev` or `main`, never use `--no-verify`, `gh pr merge` or `--delete-branch`, and never deploy
  to production.
- **Commits and pull request titles:** `type(scope): subject`, 72 characters at most; the types are
  `feat`, `fix`, `perf`, `refactor`, `test`, `docs`, `ci`, `build`, `chore` and `revert`. `feat`,
  `fix` and `perf` commits need a body that says why. A breaking change has `!` and a
  `BREAKING CHANGE:` line.
- **Tests** are in the same pull request as the code, and a bug fix has one that fails without it.
  Removing or weakening a test is named in the pull request. Tests give the same answer every time:
  no fixed sleeps or live network, seeded randomness, ports from `E2E_PORT`. A flaky test is marked
  `#[ignore = "flaky: why"]`, never retried into a pass.
- **Coverage,** where the repo has `tools/repo.toml`: changed lines are covered 90% in critical paths
  and 80% in standard ones.
  A line that can't be tested says `// no-cover: reason`; a critical file no test builds says
  `// no-cover-file: reason`.
- **Pull requests:** one purpose, under 400 changed lines where possible, every section of the
  template filled in, a `CHANGELOG.md` line when users or dependents will notice.
- **Review** by a session that did not write the code, for critical code, core's public API or a
  live client site, and whenever the checks themselves change. Its comment ends
  `Reviewed <commit>: pass` or `Reviewed <commit>: changes needed`. After a review, add commits and
  don't rewrite; a later change needs the reviewer to look again.
- **Never** write secrets or personal data into the repo, delete a branch you have not proved
  merged, or commit someone else's uncommitted work.
- **Context:** every command an agent sends re-reads its whole conversation. Send commands that don't
  need each other's output together, and start unrelated work in a new session.

More: the comments at the top of each script in `tools/`.
