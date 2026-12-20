Goal: When I run lazydiff in a repository that holds another git repository, such as `pi-workers` with its `wiki/`, I see and act on the changes of both, without starting a second lazydiff.

Updated: 2026-12-20 21:03 +0800

Claude sessions:
- `2c720320-e549-4473-9bf7-025384a08227`: found why `wiki/` is missing; agreed the behavior with the human; drafted this goal (the human confirmed it on 2026-12-20); wrote the spec; built `Repos` and the sections; checked criteria 1–5

## Empirical Criteria
Each check runs in a scratch repo, with the app driven through tmux, unless it names `pi-workers`.
- [x] 1. The new spec scenarios for nested repositories pass: a nested repo's changes listed in its own section, its branch lines in the branch panel, no section when it has no changes, and "Changes (N)" counting every repository. Evidence: in tmux, rows `·M a.txt`, `wiki/`, `·M Home.md`, `?? new.md` under "Changes (3)"; no section with a clean wiki; branch panel `wiki/ master (no upstream)` / `7e8e84d add home` under the outer lines; `wiki/`, `.wiki/`, `notes/` shown, `build/src/` and `node_modules/pkg/` not, no `?? notes/` row; j skips the header; a click on the header keeps `a.txt`; `newrepo/` showed only after a restart, 2026-12-20.
- [x] 2. Space (stage), "d" (discard), "e" (nvim) and the diff pane act on the nested repository's file inside that repository: after staging `wiki/a.md`, `git -C wiki status --porcelain` shows `A  a.md` and the outer repo's status is unchanged. Evidence: Space gave `M  Home.md` in wiki; d+y asked "Discard all changes to wiki/Home.md? y/n" and restored it; `e` opened `wiki/Home.md` in nvim; y 2 copied `wiki/new.md`; outer `git status --short` was the same before and after, 2026-12-20.
- [x] 3. An edit to a file in the nested repository appears without a key press, within about a second. Evidence: a new file in the outer repo, the ignored `wiki/` and the untracked `notes/` appeared in 0.36, 0.33 and 0.34 s; 3 s of writes to `build/` and `wiki/build/` ran `git status` 0 times, 2026-12-20.
- [x] 4. A nested repository that is ignored only because its parent folder is ignored (like `build/src/` or anything under `node_modules/`) is not shown. Evidence: see criterion 1, 2026-12-20.
- [x] 5. In `~/src/pi-workers`, lazydiff shows the `wiki/` section with its changed files, and does not show `apps/android/native/gws/build/src/`. Evidence: `GOAL_smooth-dev-loop.md`, then `wiki/` with its 7 files; branch panel shows both; neither repo's status changed, 2026-12-20.
- [ ] 6. The existing spec scenarios still pass, and `cargo build --release` and `cargo clippy` show no new warnings. Partial evidence: build and clippy show 0 warnings, as before; a tmux script of the single-repository scenarios (status codes, Space, discard, copy, live refresh, nearest selection, no commits yet, quit) passed 36/36 on the old and the new build; upstream ↑1 ↓1 shown. Not rerun: the diff-pane scenarios and "Keys respond while git is slow", 2026-12-20.

## Plan
- [x] Write the scenarios into `docs/spec/` (file list, branch panel) and the terms into `docs/ubiquitous-language.md`.
- [x] Find nested repositories once at startup.
- [x] Hold one `Repo` per repository in the worker; route each action and each watched path to its repository.
- [x] Render the file list in sections and the branch panel with two lines per repository.
- [ ] Run every criterion and record the evidence.

Decided 2026-12-20 with the human:
- Find nested repos only at startup. A repo created while lazydiff runs shows after a restart.
- A nested repo counts only when git reports that folder itself as ignored or untracked (`git status --ignored -unormal`) and it holds `.git`. So `wiki/` and `.wiki/` count; repos under an ignored parent such as `node_modules/` or `build/` do not. Measured in `pi-workers`: this scan takes about 160 ms, against 16 ms for the normal refresh, so it runs only once.
- File list: the outer repo's files first, then a `wiki/` header with its files. A nested repo with no changes has no section.
- Branch panel: two lines for every repository, always shown, outer repo first.
- "o" still opens the outer repo root in Zed.
- "Changes (N)" counts files of every repository. Paths for nvim and copy start from the outer root, such as `wiki/Home.md`.

## Notes
- Pre-existing, outside this goal: after a malformed mouse sequence (`\e[<0;5;7` then a newline) lazydiff stops refreshing on its own, while keys still work. The build before this change does the same.
- Test scripts live in the session scratchpad and are not kept.
