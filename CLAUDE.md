# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

lazydiff is a small terminal app (Rust, ratatui) that shows the changes since the last commit, and stages or discards them file by file. See `README.md` for the keys.

## Commands

```sh
cargo build --release
cargo clippy --all-targets --locked -- -D warnings
tests/acceptance.sh                    # tests target/release/lazydiff, so build it first
tests/acceptance.sh path/to/lazydiff   # tests another binary
```

- `tests/acceptance.sh` is the only test suite; `cargo test` runs 0 tests. It drives the real binary in tmux, and needs macOS (`pbcopy`, `pbpaste`), `tmux`, `git` and `nvim`.
- It has no option to run one scenario. Each scenario is a function with one `run "<behavior>" <function>` line at the end of the script, so comment out the other `run` lines for the moment.
- Do not run `cargo fmt` on the whole repository. The code is not formatted with rustfmt's defaults, so it rewrites lines that your change does not touch.

## Documentation

- `docs/spec/` holds the behavior as Gherkin, one feature file for each panel or action. `lazydiff.md` holds the rules that span the whole view. The specs cover more cases than `tests/acceptance.sh`, which is a smoke test of the main actions.
- `docs/ubiquitous-language.md` gives each idea one name, its name in the code, and the words to avoid. Use these names in the code, the specs and the screen text.

## Pull requests

Write each PR description from `.github/pull_request_template.md`. Keep its sections, and delete its comments.

## Architecture

Two threads talk through channels, so keys never wait for git:

- **UI thread** (`src/main.rs`, `App`): the only reader of terminal input, so nvim gets the terminal to itself while it runs. It sends requests to `GitWorker`, and applies the `Update`s that come back between frames.
- **Worker thread** (`src/worker.rs`, `serve`): runs the git commands for status, diffs, staging and discarding. The file watcher sends to the same request queue. The worker takes everything in the queue at once, so only the newest diff request runs, and it groups file events into one refresh.

A diff can arrive after the selection has moved. `App::apply_diff` drops a diff that is not of the selected file.

`src/git.rs` hides git behind `Repos`: the outer repository first, then the nested repositories found at startup. A `Change` carries its `repo_dir`, which routes each action to the right repository. Paths in a `Change` are relative to that repository; use `path_from_root()` for paths on screen.

`src/file_list.rs` turns the flat, sorted changes into section header, folder and file rows. Only file rows can be selected.

### Rules that git commands must keep

- Run git through `Repo::command` or its wrappers. It passes `--no-optional-locks`, because a refresh that writes `.git/index` would wake the watcher and refresh forever.
- `Repo::run` adds `--literal-pathspecs`, so a file named `[id].tsx` does not also match `i.tsx`.
- Stage and discard act only on the selected file. Unstaging or discarding a rename also covers its old name, but discard keeps a new file that has taken that name.
- `Repo::diff` marks unstaged lines by comparing three diffs (HEAD to work tree, index to work tree, HEAD to index) by line number. Keep their options the same, or the numbers stop matching.
- A repository can have no commits. Check `has_head()` before you use `HEAD`.
