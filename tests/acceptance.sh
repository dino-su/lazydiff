#!/usr/bin/env bash
# Smoke test: shows in a few seconds that each main action of docs/spec/ works in the real binary.
#
# Usage: tests/acceptance.sh [path/to/lazydiff]
# Needs: tmux, git, nvim, pbcopy/pbpaste (macOS). Saves and restores the clipboard.
set -uo pipefail

BIN_ARG=${1:-target/release/lazydiff}
BIN="$(cd "$(dirname "$BIN_ARG")" && pwd)/$(basename "$BIN_ARG")"
WORK=$(cd "$(mktemp -d "${TMPDIR:-/tmp}/lazydiff-acceptance.XXXXXX")" && pwd -P)
SOCKET="lazydiff-acceptance-$$"
CLIPBOARD_BEFORE=$(pbpaste 2>/dev/null)

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com
# A check that locked the index could make lazydiff's own git command fail.
export GIT_OPTIONAL_LOCKS=0

T() { tmux -L "$SOCKET" "$@"; }
cleanup() {
  T kill-server 2>/dev/null
  printf %s "$CLIPBOARD_BEFORE" | pbcopy
  rm -rf "$WORK"
}
trap cleanup EXIT

# The user's nvim config must not decide the result.
mkdir "$WORK/bin"
printf '#!/bin/sh\nexec "%s" --clean "$@"\n' "$(command -v nvim)" >"$WORK/bin/nvim"
chmod +x "$WORK/bin/nvim"

# ---------- driving the app ----------

start() {
  T kill-session -t app 2>/dev/null
  T new-session -d -s app -x 160 -y 45 -c "$PWD" "PATH='$WORK/bin:$PATH' '$BIN'; echo \"lazydiff exited \$?\"; sleep 600"
  eventually screen_has "Changes ("
}

keys() { T send-keys -t app "$@"; }
click() { T send-keys -t app -l $'\e[<0;'"$1;$2"'M'$'\e[<0;'"$1;$2"'m'; }
screen() { T capture-pane -p -t app; }
screen_has() { screen | grep -qF -- "$1"; }
screen_lacks() { ! screen_has "$1"; }
selected() { screen_has "┌ $1 ─"; }
# The first column holds only the selected file's mark.
rows() { screen | awk -F'│' 'NR==1{next} /^└/{exit} {sub(/^(▌| )/,"",$2); sub(/ +$/,"",$2); if($2!="") print $2}'; }
rows_are() { [ "$(rows)" = "$(printf '%s\n' "$@")" ]; }
file_holds() { [ "$(cat "$1")" = "$2" ]; }
clipboard_is() { [ "$(pbpaste)" = "$1" ]; }

eventually() {
  local deadline=$((SECONDS + 10))
  until "$@"; do
    [ $SECONDS -ge $deadline ] && return 1
    sleep 0.05
  done
}

# ---------- results ----------

FAILED=0
PROBLEMS=0

check() {
  eventually "$@" && return
  PROBLEMS=$((PROBLEMS + 1))
  echo "      not seen: $*"
  screen | sed 's/^/      | /'
}

run() {
  PROBLEMS=0
  mkdir "$WORK/$2" && cd "$WORK/$2" && git init -q -b main || exit 1
  "$2"
  if [ $PROBLEMS -eq 0 ]; then echo "PASS  $1"; else echo "FAIL  $1" && FAILED=$((FAILED + 1)); fi
}

# ---------- scenarios ----------

commit_files() {
  for file in "$@"; do mkdir -p "$(dirname "$file")" && echo old >"$file"; done
  git add . && git commit -qm "init commit"
}

lists_changes() {
  commit_files a.txt gone.txt old.txt pages/i.tsx
  echo staged >>a.txt && git add a.txt && echo later >>a.txt
  rm gone.txt
  mkdir docs && git mv old.txt docs/new.txt
  echo edit >>pages/i.tsx
  git init -q tools/dep && echo new >tools/dep/a.md
  echo wiki/ >>.git/info/exclude && git init -q -b master wiki && echo new >wiki/Home.md
  start
  check rows_are "MM a.txt" "▼ docs" "  R· new.txt ← old.txt" "·D gone.txt" "▼ pages" "  ·M i.tsx" "▼ tools" "  ?? dep/" "wiki/" "?? Home.md"
  check screen_has "main (no upstream)"
  check screen_has "wiki/ master (no upstream)"
}

shows_diffs() {
  commit_files a.txt b.txt
  echo staged >>a.txt && git add a.txt && echo later >>a.txt
  echo edit >>b.txt
  start
  check screen_has "│  +staged"
  check screen_has "│▎ +later"
  keys j
  check selected b.txt
  check screen_has "+edit"
  click 10 2
  check selected a.txt
}

# "[id].tsx" is also a pattern that matches "i.tsx", which must be left alone.
stages_only_the_selected_file() {
  commit_files 'pages/[id].tsx' pages/i.tsx
  echo edit >>'pages/[id].tsx' && echo edit >>pages/i.tsx
  start
  keys Space
  check rows_are "▼ pages" "  M· [id].tsx" "  ·M i.tsx"
  keys Space
  check rows_are "▼ pages" "  ·M [id].tsx" "  ·M i.tsx"
}

discards_only_the_selected_file() {
  commit_files 'pages/[id].tsx' pages/i.tsx
  echo edit >>'pages/[id].tsx' && echo edit >>pages/i.tsx
  start
  keys d
  check screen_has "Discard all changes to pages/[id].tsx? y/n"
  keys n
  check screen_lacks "Discard all changes"
  check rows_are "▼ pages" "  ·M [id].tsx" "  ·M i.tsx"
  keys d y
  check rows_are "▼ pages" "  ·M i.tsx"
  check file_holds 'pages/[id].tsx' old
}

discards_a_rename() {
  commit_files old.txt
  git mv old.txt new.txt && echo precious >old.txt
  start
  check rows_are "R· new.txt ← old.txt" "?? old.txt"
  keys d y
  check rows_are "·M old.txt"
  check file_holds old.txt precious
}

acts_inside_a_nested_repository() {
  commit_files a.txt
  echo wiki/ >>.git/info/exclude && git init -q wiki && (cd wiki && commit_files Home.md && echo edit >>Home.md)
  start
  keys Space
  check rows_are "wiki/" "M· Home.md"
  keys d y
  check screen_has "Changes (0)"
  check file_holds wiki/Home.md old
}

copies_a_path() {
  mkdir src && echo new >src/file.rs
  start
  check selected src/file.rs
  keys y 2
  check clipboard_is src/file.rs
}

follows_other_programs() {
  commit_files a.txt
  start
  echo live-edit >>a.txt
  check screen_has "+live-edit"
  git commit -qam all
  check screen_has "Changes (0)"
}

edits_in_nvim() {
  commit_files a.txt
  echo edit >>a.txt
  start
  check selected a.txt
  keys e
  check screen_lacks "Changes ("
  keys G o from-nvim Escape ":wq" Enter
  check screen_has "+from-nvim"
}

hides_the_sidebar_and_quits() {
  start
  keys s
  check screen_lacks "Changes ("
  keys s
  check screen_has "Changes ("
  keys q
  check screen_has "lazydiff exited 0"
}

run "lists every change, by folder and repository" lists_changes
run "shows the selected file's diff, and marks unstaged lines" shows_diffs
run "Space stages and unstages only the selected file" stages_only_the_selected_file
run "d discards only the selected file, after y" discards_only_the_selected_file
run "d on a rename keeps a new file that has the old name" discards_a_rename
run "Space and d act inside a nested repository" acts_inside_a_nested_repository
run "y copies the path" copies_a_path
run "changes from other programs appear" follows_other_programs
run "e edits in nvim and comes back" edits_in_nvim
run "s hides the sidebar, and q quits" hides_the_sidebar_and_quits

echo
echo "$FAILED failed"
[ "$FAILED" -eq 0 ]
