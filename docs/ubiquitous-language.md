# lazydiff ubiquitous language

Each term below names one idea, and the spec (the feature files in `docs/spec/`), the screen and the code all use it. Terms are grouped by the part of the screen they belong to. Under each term, "Code" gives its name in the source, and "Avoid" lists words that blur it.

## Repositories

### outer repository

The git repository that holds the folder where lazydiff starts. Paths on screen start from its root.

- Code: `Repos` (the first one), `root`
- Avoid: main repo, parent repo

### nested repository

A git repository inside the outer repository whose folder git reports as ignored or untracked, such as `wiki/`. lazydiff finds them once, when it starts.

- Code: `Repos`, `nested_dirs`
- Avoid: submodule, sub-repo, child repo

## Sidebar

### sidebar

The left column, which holds the file list and the branch panel. `s` hides and shows it.

- Code: `sidebar_hidden`, `draw_sidebar`
- Avoid: left pane, drawer

## File list

### section header

The row with a nested repository's folder, such as `wiki/`, above that repository's changed files. It cannot be selected.

- Code: `Row::Header`
- Avoid: group, divider

### folder row

The row with a folder's name, such as `▼ src`, above the changed files inside it. Folders that hold only one folder share a row, such as `▼ ui/panes`. It cannot be selected or closed.

- Code: `Row::Folder`
- Avoid: directory, node

### file list

The left pane, titled "Changes (N)", with one row per changed file, grouped under folder rows.

- Code: `changes`, `list`, `draw_files`
- Avoid: changes pane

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

### unstaged mark

The `▎` before a line of a partly staged file's diff that is not staged yet.

- Code: `DiffLine::is_marked_unstaged`, `UNSTAGED_MARK`
- Avoid: bullet, dirty marker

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
