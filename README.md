# lazydiff

lazydiff is a small personal tool. It shows the changes since the last commit in the terminal. From there I can fix a file in nvim or open the whole repository in Zed.

## What it helps with

- **Missing a change.** Every file that differs from the last commit (HEAD) is listed, new untracked files too, and the list updates within a second.
- **Reading two diffs.** Each file shows one diff against HEAD, staged and unstaged parts together. In a partly staged file, `▎` marks the lines that are not staged yet, and staged changes that the work tree no longer has come first.
- **Accepting work file by file.** Space stages the file you have reviewed, so what is left is what you still need to check.
- **Losing track of the branch.** A panel shows the branch, how many commits it is ahead of or behind its upstream (the remote branch it tracks), and the last commit.

## Requirements

- Rust 1.91 or later, to build.
- `git` on `PATH`.
- Optional: `nvim` for `e`, `zed` for `o`, and `pbcopy` (macOS) for `y`.

## Install

Build from source and copy the binary to a directory on your `PATH`:

```sh
cargo build --release
mkdir -p ~/.local/bin
install -m 755 target/release/lazydiff ~/.local/bin/lazydiff
```

## Usage

Run it inside any git repository:

```sh
lazydiff
```

### Keys

| Key                      | Action                                         |
| ------------------------ | ---------------------------------------------- |
| `j` / `k`, `Down` / `Up` | Select the next / previous file                |
| `Ctrl-d` / `Ctrl-u`      | Scroll the diff pane half its height down / up |
| `J` / `K`                | Scroll the diff pane one line down / up        |
| `Space`                  | Stage the file, or unstage a fully staged file |
| `d`                      | Discard the file's changes, after you confirm  |
| `e`                      | Edit the selected file in nvim                 |
| `o`                      | Open the repository in Zed                     |
| `y`                      | Copy the file name or path                     |
| `s`                      | Hide or show the sidebar                       |
| `q` / `Esc` / `Ctrl-c`   | Quit                                           |
