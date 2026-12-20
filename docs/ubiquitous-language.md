# lazydiff ubiquitous language

Each term below names one idea, and the spec (the feature files in `docs/spec/`), the screen and the code all use it. Terms are grouped by the part of the screen they belong to. Under each term, "Code" gives its name in the source, and "Avoid" lists words that blur it.

## File list

### file list

The left pane, titled "Changes (N)", with one row per changed file.

- Code: `changes`, `list`, `draw_files`
- Avoid: changes pane, tree

### changed file

A file that differs from HEAD in the index or the work tree, untracked files included.

- Code: `Change`
- Avoid: diff, entry, item

### status code

The two letters before a path, as `git status --short` gives them, with `·` standing for a space. The first letter is the index, the second is the work tree.

- Code: `Change::status`
- Avoid: state, flag

### selected file

The changed file that the diff pane, Space, `y` and `e` act on.

- Code: `selected`, `select`
- Avoid: current, focused, active

## Diff pane

### diff pane

The right pane: the selected file's diff against HEAD, staged and unstaged together.

- Code: `diff`, `draw_diff`
- Avoid: preview, viewer

### hunk

One `@@` block of a diff.

- Avoid: chunk, patch

## Branch panel

### branch panel

The panel under the file list. It shows the branch, its upstream, ahead and behind, and the last commit.

- Code: `Branch`, `draw_branch`
- Avoid: status bar, header

### upstream

The remote branch that the current branch tracks, such as `origin/main`.

- Code: `Branch::upstream`
- Avoid: remote, origin

### ahead / behind

Ahead (↑) counts the commits on the branch that the upstream lacks. Behind (↓) counts the reverse.

- Code: `Branch::ahead`, `Branch::behind`
- Avoid: unpushed, unpulled

### last commit

The short hash and subject of HEAD, as the branch panel shows them.

- Code: `Branch::last_commit`
- Avoid: head, tip

## Status line

### status line

The bottom line: the last message, then the key help.

- Code: `message`
- Avoid: footer, toast
