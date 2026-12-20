Goal: In any git repository, I can run one light terminal command that lists the files changed against HEAD and shows the diff of the selected file. The view follows edits made by me or a coding agent within about a second, and from it I can open the project in Zed or edit the selected file in nvim.

Updated: 2026-12-20 19:33 +0800

Claude sessions:
- `bb1ed610-14a0-400d-995e-590e24b1bce9`: drafted the goal, criteria and plan (the human confirmed them on 2026-12-20); built the spike `gitpeek` and checked every criterion; made the mouse wheel scroll the diff; added Enter to stage; added the branch panel; added Space to stage, then made it toggle and removed Enter, added click-to-select; the human accepted criteria 10–12 and reworded 11 for Space; refactored comments into names; fixed the late refresh after commits; wrote the spec; renamed the app to Quick Hunk (`quickhunk`); the human approved pointing the criteria to the spec and adding criterion 13; renamed the app to lazydiff; added the copy menu and the ubiquitous-language doc
- `2428a03b-1fa0-42bc-873d-adf23054b882`: reviewed the staged change; measured late refreshes and keys waiting for git; the human approved criteria 14–17 and the approach on 2026-12-20; built the git worker and the bounded, ignore-aware refresh; checked criteria 14–17; the human changed criterion 14 to a write every 20 ms

## Empirical Criteria
Each criterion points to scenarios in `docs/spec/lazydiff.md`. All checks run in a scratch repo, with the app driven through tmux.
- [x] 1. "Each kind of change is listed with its status", "A clean work tree shows an empty list" and "The diff covers staged and unstaged changes together" pass. Evidence: regression 20/20 against `quickhunk`; empty state showed "Changes (0)" and "No changes against HEAD.", 2026-12-20.
- [x] 2. "Keys move the selection one file at a time" passes. Evidence: regression 20/20 (j, k, Down, Up), 2026-12-20.
- [x] 3. "A change from another program appears without a key press", "The selected file stays selected when other files change" and "The nearest file is selected when the selected file stops changing" pass. Evidence: new file 362 ms, commit 171–237 ms in 4 runs, reset --soft 199–276 ms, fetch and checkout -b within 0.5 s; restoring b.txt selected c.txt, 2026-12-20.
- [x] 4. "\"e\" edits the selected file in nvim inside the same terminal" and "Changes made while nvim is open appear on return" pass. Evidence: after `:wq` the diff showed "+from-nvim" on the `quickhunk` build; zz.txt created during nvim was listed, 2026-12-20.
- [x] 5. "\"o\" opens the repository in Zed and keeps lazydiff running" passes. Evidence: Zed's db recorded the workspace at 17:37 +0800 and keys still worked, 2026-12-20. Not rerun after renaming `open_project` to `open_in_zed`.
- [x] 6. "Quitting" passes for q, Esc and Ctrl-c. Evidence: each gave `EXIT=0` and `stty` showed `echo`, 2026-12-20.
- [x] 7. "Starting outside a git repository" passes. Evidence: "lazydiff: …/notrepo is not inside a git repository", exit 1, regression 20/20 against `lazydiff`, 2026-12-20.
- [x] 8. "Scroll keys move the diff by half a pane or by one line" and "Selecting another file shows its diff from the top" pass. Evidence: from 14 lines down, Ctrl-d gave 27, Ctrl-u gave 1, J gave 15, K gave 13; regression 20/20, 2026-12-20.
- [x] 9. "Diff lines are colored by their kind" passes. Evidence: `@@` `38;5;6`, `+` `38;5;2`, `-` `38;5;1` in regression 20/20, 2026-12-20.
- [x] 10. "The mouse wheel scrolls the diff wherever the pointer is" passes. Evidence: regression 20/20, 2026-12-20.
- [x] 11. "Space stages a file with unstaged changes, and unstages a fully staged file", "Unstaging a staged rename unstages both sides", "Unstaging works before the first commit" and "Enter does not stage" pass. Evidence: two presses per kind matched `git status`; no-commit repo `A·`↔`??`; regression 20/20, 2026-12-20.
- [x] 12. "The panel shows branch, upstream, ahead and behind, and the last commit" passes. Evidence: ↑1, ↑1 ↓1, feature (no upstream), HEAD (no branch), no commits yet, 2026-12-20.
- [x] 13. "Clicking a file selects it", "Clicking a scrolled list selects the file I see" and "Clicking outside the file rows keeps the selection" pass. Evidence: f18.txt top row, fourth row selected f21.txt; clicks on borders, empty rows and other panes kept the selection; regression 20/20, 2026-12-20.
- [x] 14. "A change appears within 1 second while another program keeps writing" passes in 5 of 5 runs, with a write every 20 ms (the human changed it from 50 ms on 2026-12-20, because the old build also passed at 50 ms). Evidence: the new build 60–103 ms in 5 runs; the old build did not show the file within 5 s in any of 5 runs, 2026-12-20.
- [x] 15. "Writes to ignored files do not refresh the view" passes: 3 s of writes every 50 ms to an ignored file run `git status` 0 times, counted with a stand-in `git`. Evidence: 0 runs (the old build: 4); a tracked write afterwards still showed in 284 ms, 2026-12-20.
- [x] 16. "Keys respond while git is slow" passes: with git taking 0.5 s, `j` moves the selection within 100 ms. Before the change: 608–692 ms, 2026-12-20. Evidence: 10–11 ms in 4 presses; the diff followed after 617–629 ms, 2026-12-20.
- [x] 17. The regression run still passes 20/20. Evidence: 20/20, 2026-12-20.

## Plan
- [x] Decide the stack. Decided 2026-12-20: Rust with ratatui, crossterm and notify, because cargo is installed and Go is not.
- [x] Decide the scope questions.
  - Decided 2026-12-20: list untracked files; their diff shows the whole file as added, so files a coding agent creates are visible.
  - Decided 2026-12-20: the diff pane scrolls with Ctrl-d/Ctrl-u (half page) and J/K (one line); j/k stay on the file list; a new selection starts the diff at the top.
  - Decided 2026-12-20: color the plain `git diff` output ourselves (+ green, - red, @@ cyan), so it looks the same in every repo and needs no ANSI parsing.
- [x] Scaffold the project and read the changed-file list from `git status --porcelain`.
- [x] Render the file list and the diff pane; add navigation.
- [x] Watch the work tree and `.git`, debounce events, and refresh. Decided 2026-12-20: one thread polls keys and file events, so nvim gets the terminal alone; git runs with `--no-optional-locks` so a refresh never writes `.git/index` and triggers itself.
- [x] Add `e` (suspend, run nvim, resume) and `o` (spawn zed, detached).
- [x] Run every criterion in tmux and record the evidence.
- [x] Make the mouse wheel scroll the diff, not the file list (the human's request, 2026-12-20). Decided 2026-12-20: turn on mouse capture, because without it the terminal turns the wheel into arrow keys, which move the list; the wheel scrolls the diff 3 lines wherever the pointer is. Cost: selecting text with the mouse now needs the terminal's bypass modifier (often Option or Shift).
- [x] Stage the selected file with Enter (the human's request, 2026-12-20). Decided 2026-12-20: Enter only stages, it does not toggle; it stages the new path alone, because a rename shows only once staged and `git add` refuses its old path (seen: exit 128 on an `RM` rename).
- [x] Space stages too (the human's request, 2026-12-20).
- [x] Space toggles stage and unstage; Enter no longer stages (the human's decision, 2026-12-20). A file with any unstaged part is staged whole; a fully staged file is unstaged, both sides of a rename together; with no commit yet, unstage uses `git rm --cached`.
- [x] A left click on a file in the list selects it (the human's request, 2026-12-20). Clicks on borders, empty rows or other panes do nothing; the click follows the list when it has scrolled.
- [x] Let names and types carry what comments said, in git.rs and main.rs (the human's notes, 2026-12-20); one-line comments stay only for reasons a name cannot hold.
- [x] Fix late refreshes after a commit (found by the regression run, 2026-12-20). Cause: the loop read one file event per 50 ms pass, so a commit's ~80 events delayed the refresh by about 4 s. Now each pass drains every queued event. Evidence: commit check failed 4 of 4 runs before, passed 4 of 4 after (171–237 ms).
- [x] Document the app's behavior as a Gherkin feature file in `docs/spec/lazydiff.md` (the human's request, 2026-12-20). Claims not covered by earlier checks (empty state, nearest selection, Esc and Ctrl-c quit) were checked in tmux before writing them.
- [x] Rename the app (the human's decision, 2026-12-20): full name "Quick Hunk", command `quickhunk`, so the name people read matches what they type. Evidence: regression 20/20 against `target/debug/quickhunk`.
- [x] Rename the app again (the human's decision, 2026-12-20): `lazydiff`, with the spec at `docs/spec/lazydiff.md`. Decided knowing that GitHub `Ataraxy-Labs/lazydiff` (167 stars, same purpose) and the crates.io crate `lazydiff` already exist. Evidence: regression 20/20 against `target/debug/lazydiff`.
- [x] Consider sem as the backbone (2026-12-20). Decided: keep git only for now; sem skips untracked files and has no staging. An optional entity view could be a later goal.
- [x] `y` opens a copy menu: file name, relative path or absolute path, copied with `pbcopy` (the human's request, 2026-12-20). Decided: the relative path is relative to the repository root, as the file list shows it; macOS only for now. Evidence: 1, j+Enter, 3 and k+Enter copied the right text; Esc and q closed it without copying; clicks are ignored while it is open; regression 20/20. Spec rule added.
- [x] Write the ubiquitous language in `docs/ubiquitous-language.md` (the human's request, 2026-12-20).
- [x] Show branch info in a panel under the file list (the human's request, 2026-12-20). Decided 2026-12-20: show branch, upstream with ahead/behind, and HEAD's short hash and subject; read the branch from the same `git status --branch` call.
- [x] Refresh at most 100 ms after the last change and at most 500 ms after the first change of a burst; drop events for ignored paths with one `git check-ignore --stdin` per batch; changes under `.git` always count (approved by the human, 2026-12-20).
- [x] Run status, diff and staging on one worker thread; the UI drops a diff for a file that is no longer selected (approved by the human, 2026-12-20).
- [x] Add the scenarios for criteria 14–16 to the spec.
- [x] Measure criteria 14–17 and record the evidence. The checks ran against both the old build and the new one.

## Notes
- Regression script: `/private/tmp/claude-501/s/145017470912/scratchpad/regress.py <scratch dir>` runs 20 checks in tmux; it is scratch and may be gone after a reboot.
- Probe for criteria 14–16: `/private/tmp/claude-501/s/644729979083/scratchpad/criteria.py <scratch dir>`, with stand-in `git` scripts in `<scratch dir>/shim` (slow) and `<scratch dir>/countshim` (counts runs); also scratch.
