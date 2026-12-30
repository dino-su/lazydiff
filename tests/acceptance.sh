#!/usr/bin/env bash
# Checks lazydiff against the scenarios in docs/spec/ by driving the real binary in tmux,
# in throwaway git repositories, so any build can be checked the same way.
#
# Usage: tests/acceptance.sh [path/to/lazydiff] [part of a scenario name]
# Needs: tmux, git, nvim, pbcopy/pbpaste (macOS). Saves and restores the clipboard.
# DEBUG=1 prints the screen at each failed check.
set -uo pipefail

BIN_ARG=${1:-target/release/lazydiff}
BIN="$(cd "$(dirname "$BIN_ARG")" && pwd)/$(basename "$BIN_ARG")"
FILTER=${2:-}
REAL_GIT=$(command -v git)
REAL_NVIM=$(command -v nvim)
WORK=$(cd "$(mktemp -d "${TMPDIR:-/tmp}/lazydiff-acceptance.XXXXXX")" && pwd -P)
SHIM="$WORK/shim"
SOCKET="lazydiff-acceptance-$$"
TERMINAL_COLUMNS=160
TERMINAL_ROWS=45
ROWS_AROUND_DIFF_PANE=3
HALF_DIFF_PANE=$(((TERMINAL_ROWS - ROWS_AROUND_DIFF_PANE) / 2))
CLIPBOARD_BEFORE=$(pbpaste 2>/dev/null)

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com

T() { tmux -L "$SOCKET" "$@"; }
cleanup() {
  T kill-server 2>/dev/null
  printf %s "$CLIPBOARD_BEFORE" | pbcopy
  rm -rf "$WORK"
}
trap cleanup EXIT

# Stand-ins on lazydiff's PATH, so a run can count and slow git, and never touches the user's editors.
mkdir -p "$SHIM"
cat >"$SHIM/git" <<EOF
#!/bin/sh
case " \$* " in *" status "*) echo status >>"\$GIT_LOG" ;; esac
if [ -n "\${GIT_DELAY:-}" ]; then
  case " \$* " in *" status "*|*" diff "*) sleep "\$GIT_DELAY" ;; esac
fi
exec "$REAL_GIT" "\$@"
EOF
cat >"$SHIM/nvim" <<EOF
#!/bin/sh
exec "$REAL_NVIM" --clean "\$@"
EOF
cat >"$SHIM/zed" <<EOF
#!/bin/sh
echo "\$@" >"$WORK/zed.log"
EOF
chmod +x "$SHIM"/*

# ---------- driving the app ----------

start() {
  local dir=${1:-$PWD}
  T kill-session -t app 2>/dev/null
  : >"$WORK/git.log"
  T new-session -d -s app -x "$TERMINAL_COLUMNS" -y "$TERMINAL_ROWS" -c "$dir" \
    "PATH='$SHIM:$PATH' GIT_LOG='$WORK/git.log' GIT_DELAY='${GIT_DELAY:-}' '$BIN'; echo \"lazydiff exited \$?\"; stty -a | tr ' ' '\n' | grep -x -- '-*echo'; sleep 600"
  shows "Changes (" 5
}

screen() { T capture-pane -p -t app "$@"; }
keys() { T send-keys -t app "$@"; }
click() {
  local column=$1 row=$2
  T send-keys -t app -l $'\e[<0;'"$column;$row"'M'$'\e[<0;'"$column;$row"'m'
}
wheel_down() {
  local column=$1 row=$2
  T send-keys -t app -l $'\e[<65;'"$column;$row"'M'
}

within() {
  local tries
  tries=$(awk "BEGIN{print int($1 / 0.05)}")
  shift
  for ((i = 0; i <= tries; i++)); do
    "$@" && return 0
    sleep 0.05
  done
  return 1
}

screen_has() { screen | grep -qF -- "$1"; }
shows() { within "${2:-3}" screen_has "$1"; }
still_lacks() { sleep 0.6 && ! screen_has "$1"; }

diff_title() { printf '┌ %s ─' "$1"; }
selected() { shows "$(diff_title "$1")" "${2:-3}"; }
stays_selected() { sleep 0.4 && selected "$1" 0; }

# The first column holds only the selected file's mark.
file_rows() { screen | awk -F'│' 'NR==1{next} /^└/{exit} {sub(/^(▌| )/,"",$2); sub(/ +$/,"",$2); if($2!="") print $2}'; }
branch_rows() { screen | awk -F'│' '/┌ Branch/{on=1;next} on&&/^└/{exit} on{sub(/ +$/,"",$2); print $2}'; }
diff_top_line() { screen | awk -F'│' 'NR==2{print $(NF-1)}' | sed 's/ *$//'; }

lists() { file_rows | grep -q " $1\$"; }
unlisted() { ! lists "$1"; }
not_listed() { within 3 unlisted "$1"; }
rows_are() { [ "$(file_rows)" = "$(printf '%s\n' "$@")" ]; }

visible_paths_from_root() {
  file_rows | awk '
    /\/$/ && !/ / { header = $0; next }
    { match($0, /^ */); depth = RLENGTH / 2; row = substr($0, RLENGTH + 1)
      folder = depth ? folders[depth - 1] : ""
      name = substr(row, index(row, " ") + 1) }
    row ~ /^▼ / { folders[depth] = folder name "/"; next }
    { sub(/.* → /, "", name); print header folder name }'
}
row_of() { visible_paths_from_root | grep -nxF -- "$1" | cut -d: -f1; }
row_of_is_known() { [ -n "$(row_of "$1")" ]; }

select_file() {
  keys -N 60 k
  within 3 row_of_is_known "$1" || return 1
  local row
  row=$(row_of "$1")
  [ "$row" -gt 1 ] && keys -N $((row - 1)) j
  selected "$1"
}

nvim_status_line_names() { screen | grep -qE "^$1 +[0-9]+,[0-9]+ "; }
in_nvim() { within 5 nvim_status_line_names "$1"; }

clipboard_is() { [ "$(pbpaste)" = "$1" ]; }
git_status_is() { [ "$(git status --short -- "${@:2}")" = "$1" ]; }

# ---------- repositories ----------

N=0
fresh() {
  N=$((N + 1))
  local dir="$WORK/s$N"
  mkdir -p "$dir" && cd "$dir" || exit 1
  git init -q -b main
}

committed() {
  fresh
  for f in a b c q m old; do echo "$f" >"$f.txt"; done
  git add . && git commit -qm "init commit"
}

with_wiki() {
  printf 'wiki/\n' >.gitignore
  git add .gitignore && git commit -qm "ignore wiki"
  git init -q -b master wiki
  echo home >wiki/Home.md
  git -C wiki add . && git -C wiki commit -qm "add home"
}

# ---------- results ----------

PASSED=0
FAILED=()
NAME=""
PROBLEMS=()

check() {
  local what=$1
  shift
  "$@" && return
  PROBLEMS+=("$what")
  [ -n "${DEBUG:-}" ] && screen | sed 's/^/        | /'
}

run() {
  NAME=$1
  [ -n "$FILTER" ] && [[ "$NAME" != *"$FILTER"* ]] && return
  PROBLEMS=()
  local began=$SECONDS
  "$2"
  T kill-session -t app 2>/dev/null
  if [ ${#PROBLEMS[@]} -eq 0 ]; then
    PASSED=$((PASSED + 1))
    echo "PASS  $NAME ($((SECONDS - began)) s)"
  else
    FAILED+=("$NAME")
    echo "FAIL  $NAME ($((SECONDS - began)) s)"
    printf '        %s\n' "${PROBLEMS[@]}"
  fi
}

# ---------- file list ----------

sc_status_codes() {
  committed
  echo changed >>a.txt
  echo b2 >b2.txt && git add b2.txt
  rm c.txt
  echo hello >d.txt
  echo m2 >>m.txt && git add m.txt && echo m3 >>m.txt
  git mv old.txt r.txt
  start
  for row in "·M a.txt" "A· b2.txt" "·D c.txt" "?? d.txt" "MM m.txt" "R· old.txt → r.txt"; do
    check "shows \"$row\"" shows "$row"
  done
}

sc_clean() {
  committed
  start
  check 'titled "Changes (0)"' shows "Changes (0)"
  check 'diff pane says no changes' shows "No changes against HEAD."
}

sc_keys_move() {
  local key=$1 expect=$2
  committed
  echo x >>a.txt && echo x >>b.txt && echo x >>c.txt
  start
  select_file b.txt
  keys "$key"
  check "$key selects $expect" selected "$expect"
  check "diff pane shows $expect's diff" shows "diff --git a/$expect b/$expect"
}
sc_key_j() { sc_keys_move j c.txt; }
sc_key_down() { sc_keys_move Down c.txt; }
sc_key_k() { sc_keys_move k a.txt; }
sc_key_up() { sc_keys_move Up a.txt; }

sc_click_file() {
  committed
  echo x >>a.txt && echo x >>b.txt && echo x >>c.txt
  start
  shows "·M c.txt"
  click 10 4
  check "c.txt selected" selected c.txt
}

sc_click_scrolled() {
  committed
  for i in $(seq -w 1 40); do echo "$i" >"f$i.txt"; done
  start
  keys -N 60 j
  selected f40.txt
  local top
  top=$(file_rows | head -1 | sed 's/^?? //')
  local n=${top#f}
  n=$((10#${n%.txt} + 3))
  local expect
  expect=$(printf 'f%02d.txt' "$n")
  click 10 5
  check "clicking the fourth visible row selects $expect" selected "$expect"
}

sc_click_outside() {
  committed
  echo x >>a.txt && echo x >>c.txt
  start
  select_file a.txt
  click 100 10 # diff pane
  check "diff pane click keeps a.txt" stays_selected a.txt
  click 10 43 # branch panel
  check "branch panel click keeps a.txt" stays_selected a.txt
  click 10 1 # file list border
  check "border click keeps a.txt" stays_selected a.txt
  click 10 20 # empty space below the files
  check "empty space click keeps a.txt" stays_selected a.txt
}

sc_space_toggles() {
  committed
  echo x >>a.txt
  rm c.txt
  echo d >d.txt
  echo m2 >>m.txt && git add m.txt && echo m3 >>m.txt
  start
  local pairs=("a.txt|·M a.txt|M· a.txt|M  a.txt" "a.txt|M· a.txt|·M a.txt| M a.txt"
    "c.txt|·D c.txt|D· c.txt|D  c.txt" "c.txt|D· c.txt|·D c.txt| D c.txt"
    "d.txt|?? d.txt|A· d.txt|A  d.txt" "d.txt|A· d.txt|?? d.txt|?? d.txt"
    "m.txt|MM m.txt|M· m.txt|M  m.txt")
  for pair in "${pairs[@]}"; do
    IFS='|' read -r file before after short <<<"$pair"
    select_file "$file"
    shows "$before"
    keys Space
    check "$before → $after" shows "$after"
    check "git agrees on $after" git_status_is "$short" "$file"
    check "$file stays selected after Space" selected "$file"
  done
}

sc_space_rename() {
  committed
  git mv old.txt r.txt
  start
  select_file r.txt
  keys Space
  check 'shows "·D old.txt"' shows "·D old.txt"
  check 'shows "?? r.txt"' shows "?? r.txt"
  check "r.txt stays selected" selected r.txt
}

sc_space_no_commits() {
  fresh
  echo x >x.txt && git add x.txt
  start
  shows "A· x.txt"
  keys Space
  check 'shows "?? x.txt"' shows "?? x.txt"
}

sc_enter_no_stage() {
  committed
  echo x >>a.txt
  start
  shows "·M a.txt"
  keys Enter
  check 'still "·M a.txt"' still_lacks "M· a.txt"
}

sc_folders() {
  committed
  mkdir -p src/ui/panes tests
  for f in README.md src/git.rs src/main.rs src/ui/panes/diff.rs tests/a.sh; do echo 1 >"$f"; done
  git add . && git commit -qm files
  for f in README.md src/git.rs src/main.rs src/ui/panes/diff.rs tests/a.sh; do echo 2 >>"$f"; done
  start
  check "rows in order" within 3 rows_are "·M README.md" "▼ src" "  ·M git.rs" "  ·M main.rs" "  ▼ ui/panes" "    ·M diff.rs" "▼ tests" "  ·M a.sh"
}

sc_folder_renames() {
  committed
  mkdir -p src docs
  echo first >src/one.txt && echo second >src/three.txt
  git add . && git commit -qm files
  git mv src/one.txt src/two.txt && git mv old.txt docs/new.txt && git mv src/three.txt docs/two.txt
  start
  check "rows in order" within 3 rows_are "▼ docs" "  R· old.txt → new.txt" "  R· src/three.txt → two.txt" "▼ src" "  R· one.txt → two.txt"
}

with_src_main() {
  committed
  mkdir src && echo 1 >src/main.rs && git add . && git commit -qm main
  echo x >>a.txt && echo 2 >>src/main.rs
}

sc_folder_skip() {
  with_src_main
  start
  select_file a.txt
  keys j
  check "src/main.rs selected" selected src/main.rs
}

sc_folder_click() {
  with_src_main
  start
  select_file a.txt
  click 5 3
  check "a.txt stays selected" stays_selected a.txt
}

top_row_is() { [ "$(file_rows | head -1)" = "$1" ]; }
sc_folder_scroll_back() {
  committed
  mkdir src
  for i in $(seq -w 1 60); do echo "$i" >"src/f$i.txt"; done
  start
  keys -N 70 j
  selected src/f60.txt
  check "the list has scrolled" within 3 bash -c "! tmux -L '$SOCKET' capture-pane -p -t app | grep -qF '▼ src'"
  keys -N 70 k
  selected src/f01.txt
  check "top row is the folder" within 3 top_row_is "▼ src"
}

sc_name_colors() {
  committed
  echo x >>a.txt && echo x >>b.txt && git add b.txt
  echo m2 >>m.txt && git add m.txt && echo m3 >>m.txt
  echo z >z.txt
  start
  select_file z.txt
  check "a.txt has the default color" default_colored " a.txt"
  check "b.txt is green" colored 2 "b.txt"
  check "m.txt is yellow" colored 3 "m.txt"
}

sc_selected_colors() {
  committed
  echo m2 >>m.txt && git add m.txt && echo m3 >>m.txt
  start
  select_file m.txt
  check "row starts with the mark" shows "│▌MM m.txt"
  check "staged M is green, unstaged M is red" colored 2 $'M\e[38;5;1mM'
}

# ---------- discard ----------

sc_discard_asks() {
  committed
  echo x >>a.txt
  start
  select_file a.txt
  keys d
  check "prompt asks" shows "Discard all changes to a.txt? y/n"
  check 'still "·M a.txt"' shows "·M a.txt"
}

sc_discard_kinds() {
  committed
  echo x >>a.txt
  echo q2 >>q.txt && git add q.txt
  echo m2 >>m.txt && git add m.txt && echo m3 >>m.txt
  rm c.txt
  echo n >new.txt && git add new.txt
  echo n >n2.txt && git add n2.txt && echo more >>n2.txt
  echo u >u.txt
  start
  local cases=("·M a.txt|a.txt|head" "M· q.txt|q.txt|head" "MM m.txt|m.txt|head" "·D c.txt|c.txt|head"
    "A· new.txt|new.txt|gone" "AM n2.txt|n2.txt|gone" "?? u.txt|u.txt|gone")
  for c in "${cases[@]}"; do
    IFS='|' read -r before path disk <<<"$c"
    select_file "$path"
    check "shows $before" shows "$before"
    keys d && shows "Discard all changes to $path" && keys y
    check "status line says discarded $path" shows "discarded $path"
    check "list drops $path" not_listed "$path"
    check "git drops $path" git_status_is "" "$path"
    if [ "$disk" = head ]; then
      check "$path holds HEAD" [ "$(cat "$path" 2>/dev/null)" = "${path%.txt}" ]
    else
      check "$path deleted" [ ! -e "$path" ]
    fi
  done
}

sc_discard_rename() {
  committed
  git mv old.txt r.txt
  start
  select_file r.txt
  keys d && shows "Discard all changes to r.txt" && keys y
  check "status says discarded" shows "discarded r.txt"
  check "r.txt gone" [ ! -e r.txt ]
  check "old.txt back" [ "$(cat old.txt)" = old ]
  check "git clean" git_status_is ""
}

sc_discard_rename_reused_name() {
  committed
  git mv old.txt r.txt && echo precious >old.txt
  start
  select_file r.txt
  keys d && shows "Discard all changes to r.txt" && keys y
  check "status says discarded" shows "discarded r.txt"
  check "r.txt gone" [ ! -e r.txt ]
  check "new old.txt kept" [ "$(cat old.txt)" = precious ]
  check 'shows "·M old.txt"' shows "·M old.txt"
}

sc_discard_copy() {
  committed
  git config status.renames copies
  seq 9 >a.txt && git commit -qam "a content"
  echo edit >>a.txt && cp a.txt b2.txt && git add . && echo later >>a.txt
  start
  check "listed as a copy" shows "C· a.txt → b2.txt"
  select_file b2.txt
  keys d && shows "Discard all changes to b2.txt" && keys y
  check "status says discarded" shows "discarded b2.txt"
  check "b2.txt gone" [ ! -e b2.txt ]
  check "a.txt keeps its changes" [ "$(tail -2 a.txt)" = "$(printf 'edit\nlater')" ]
  check "a.txt keeps its staged part" git_status_is "MM a.txt" a.txt
}

sc_discard_no_commits() {
  fresh
  echo x >x.txt && git add x.txt
  start
  select_file x.txt
  keys d && shows "Discard all changes to x.txt" && keys y
  check 'titled "Changes (0)"' shows "Changes (0)"
  check "x.txt gone" [ ! -e x.txt ]
}

sc_discard_other_keys() {
  committed
  echo x >>a.txt
  start
  for key in n Escape q C-y; do
    select_file a.txt
    keys d && shows "Discard all changes to a.txt"
    keys "$key"
    check "$key closes the prompt" still_lacks "Discard all changes"
    check "$key keeps the change" shows "·M a.txt"
    check "$key keeps lazydiff running" still_lacks "lazydiff exited"
  done
}

sc_discard_mouse() {
  committed
  echo x >>a.txt && echo x >>c.txt
  start
  select_file a.txt
  keys d && shows "Discard all changes to a.txt"
  click 10 3
  check "a.txt stays selected" stays_selected a.txt
  check "prompt stays open" shows "Discard all changes to a.txt"
}

sc_discard_named_file() {
  committed
  echo x >>b.txt && echo x >>c.txt
  start
  select_file b.txt
  keys d && shows "Discard all changes to b.txt"
  git checkout -q -- b.txt
  selected c.txt
  keys y
  sleep 0.6
  check "c.txt keeps its change" git_status_is " M c.txt" c.txt
}

sc_discard_current_state() {
  committed
  echo u >u.txt
  start
  select_file u.txt
  keys d && shows "Discard all changes to u.txt"
  git add u.txt
  keys y
  sleep 0.6
  check "u.txt gone" [ ! -e u.txt ]
  check "git drops u.txt" git_status_is "" u.txt
}

sc_ctrl_d_scrolls() {
  committed
  seq -f 'line%03g' 200 >long.txt
  start
  select_file long.txt
  shows "+line001"
  keys C-d
  check "diff scrolls" still_lacks "+line001"
  check "no prompt" still_lacks "Discard all changes"
}

# ---------- copy ----------

sc_copy() {
  local how expect=$2
  read -ra how <<<"$1"
  committed
  mkdir -p src/deep && echo x >src/deep/file.rs
  start
  local root
  root=$(git rev-parse --show-toplevel)
  [ "$expect" = ABS ] && expect="$root/src/deep/file.rs"
  select_file src/deep/file.rs
  keys y
  check "menu lists file name" shows "1 file name     file.rs"
  check "menu lists relative path" shows "2 relative path src/deep/file.rs"
  check "menu lists absolute path" shows "3 absolute path $root/src/deep/file.rs"
  keys "${how[@]}"
  check "status line says copied" shows "copied $expect"
  check "clipboard holds $expect" clipboard_is "$expect"
  check "file stays selected" selected src/deep/file.rs
}
sc_copy_1() { sc_copy 1 file.rs; }
sc_copy_j_enter() { sc_copy "j Enter" src/deep/file.rs; }
sc_copy_3() { sc_copy 3 ABS; }
sc_copy_k_enter() { sc_copy "k Enter" file.rs; }

sc_copy_close() {
  committed
  echo x >>a.txt
  start
  for key in Escape q; do
    printf SENTINEL | pbcopy
    select_file a.txt
    keys y && shows "Copy (1-3"
    keys "$key"
    check "$key closes the menu" still_lacks "Copy (1-3"
    check "$key keeps the clipboard" clipboard_is SENTINEL
    check "$key keeps lazydiff running" still_lacks "lazydiff exited"
  done
}

sc_copy_mouse() {
  committed
  mkdir -p src/deep && echo x >src/deep/file.rs && echo x >>a.txt
  start
  select_file src/deep/file.rs
  keys y && shows "Copy (1-3"
  click 10 2
  check "file stays selected" stays_selected src/deep/file.rs
  check "menu stays open" shows "Copy (1-3"
}

# ---------- diff pane ----------

sc_diff_lines() {
  committed
  echo gone >c.txt && git commit -qam "c content" && rm c.txt
  echo changed >>a.txt
  echo hello >d.txt
  echo m2 >m.txt && git add m.txt && echo m3 >>m.txt
  git mv old.txt r.txt
  start
  for c in "a.txt|+changed" "c.txt|-gone" "d.txt|+hello" "m.txt|+m3" "r.txt|rename from old.txt"; do
    IFS='|' read -r file line <<<"$c"
    select_file "$file"
    check "$file diff shows \"$line\"" shows "$line"
  done
}

sc_diff_marks() {
  committed
  printf '%s\n' one two three four five >a.txt && git commit -qam "a content"
  printf '%s\n' one three four five staged >a.txt && git add a.txt
  printf '%s\n' one three five staged later >a.txt
  start
  select_file a.txt
  check "the title explains the mark" shows "▎ not staged"
  for line in "│  -two" "│  +staged" "│▎ -four" "│▎ +later"; do
    check "shows \"$line\"" shows "$line"
  done
}

diff_starts_with() {
  local expected
  expected=$(printf '%s\n' "$@")
  [ "$(screen | awk -F'│' -v n=$# 'NR>1 && NR<=n+1{sub(/ +$/,"",$(NF-1)); sub(/^  /,"",$(NF-1)); print $(NF-1)}')" = "$expected" ]
}

STAGED_BUT_GONE="Staged, but no longer in the work tree:"

sc_diff_staged_but_gone() {
  committed
  for f in added removed edited; do printf '%s\n' one two three >$f.txt; done
  git add . && git commit -qm "three lines"
  printf '%s\n' one two three S >added.txt
  printf '%s\n' one three >removed.txt
  printf '%s\n' one draft three >edited.txt
  echo new >n.txt
  git add .
  printf '%s\n' one two three >added.txt
  printf '%s\n' one two three >removed.txt
  printf '%s\n' one final three >edited.txt
  rm n.txt
  start
  for c in "added.txt|+S" "removed.txt|-two" "edited.txt|+draft" "n.txt|+new"; do
    IFS='|' read -r file line <<<"$c"
    select_file "$file"
    check "$file starts with \"$line\"" within 3 diff_starts_with "$STAGED_BUT_GONE" "$line" ""
  done
  select_file edited.txt
  check "edited.txt still shows the later change" shows "▎ +final"
}

sc_diff_all_staged_kept() {
  committed
  echo S >>a.txt && git add a.txt && echo later >>a.txt
  start
  select_file a.txt
  shows "+later"
  check "nothing is listed first" still_lacks "$STAGED_BUT_GONE"
}

sc_diff_no_marks() {
  committed
  echo changed >>a.txt
  start
  select_file a.txt
  shows "+changed"
  check "no mark while not staged" still_lacks "▎"
  git add a.txt
  shows "M· a.txt"
  check "no mark once fully staged" still_lacks "▎"
}

sc_diff_colors() {
  committed
  echo changed >a.txt
  start
  select_file a.txt
  shows "+changed"
  check "+ line is green" colored 2 "+changed"
  check "- line is red" colored 1 "-a"
  check "@@ line is cyan" colored 6 "@@ -1 +1 @@"
}

colored() {
  local color=$1 text=$2
  T capture-pane -p -e -t app | LC_ALL=C grep -qF $'\e[38;5;'"${color}m$text"
}

default_colored() { T capture-pane -p -e -t app | LC_ALL=C grep -qF $'\e[39m'"$1"; }

NEW_FILE_DIFF_HEADER_LINES=6
diff_offset() {
  [[ "$(diff_top_line)" =~ ^\+line([0-9]+)$ ]] || { echo -1; return; }
  echo $((NEW_FILE_DIFF_HEADER_LINES + 10#${BASH_REMATCH[1]} - 1))
}

sc_scroll_keys() {
  committed
  seq -f 'line%03g' 200 >long.txt
  start
  select_file long.txt
  shows "+line001"
  for c in "C-d|$HALF_DIFF_PANE" "C-u|-$HALF_DIFF_PANE" "J|1" "K|-1"; do
    IFS='|' read -r key delta <<<"$c"
    for _ in $(seq 30); do keys J; done
    sleep 0.2
    local before after
    before=$(diff_offset)
    keys "$key"
    sleep 0.2
    after=$(diff_offset)
    check "$key moves the diff by $delta (from $before to $after)" [ $((after - before)) -eq "$delta" ]
    for _ in $(seq 60); do keys K; done
  done
}

sc_wheel() {
  committed
  seq -f 'line%03g' 200 >long.txt
  echo x >>a.txt
  start
  for place in "100|diff pane" "10|file list"; do
    IFS='|' read -r col what <<<"$place"
    select_file long.txt
    for _ in $(seq 60); do keys K; done
    sleep 0.2
    local before after
    before=$(diff_top_line)
    wheel_down "$col" 10
    sleep 0.2
    after=$(diff_top_line)
    check "wheel over the $what scrolls 3 lines ($before → $after)" [ "$after" = "--- /dev/null" ]
    [ "$before" = "diff --git a/long.txt b/long.txt" ] || PROBLEMS+=("diff not at top before the wheel over the $what")
    check "long.txt stays selected" selected long.txt
  done
}

sc_select_resets_scroll() {
  committed
  seq -f 'line%03g' 200 >long.txt
  echo x >>a.txt
  start
  select_file long.txt
  for _ in $(seq 26); do keys J; done
  sleep 0.2
  select_file a.txt
  select_file long.txt
  sleep 0.2
  check "long.txt diff starts at the top" [ "$(diff_top_line)" = "diff --git a/long.txt b/long.txt" ]
}

# ---------- branch panel ----------

with_remote() {
  local remote="$WORK/remote$N.git"
  git init -q --bare -b main "$remote"
  git remote add origin "$remote"
  git push -q -u origin main
}

sc_branch_upstream() {
  committed
  with_remote
  echo l >l.txt && git add l.txt && git commit -qm "local unpushed commit"
  start
  check 'shows "main → origin/main ↑1"' shows "main → origin/main ↑1"
  check "shows the last commit" shows "$(git log -1 --format='%h local unpushed commit')"
  git clone -q "$WORK/remote$N.git" "$WORK/other$N"
  (cd "$WORK/other$N" && echo o >o.txt && git add o.txt && git commit -qm other && git push -q)
  git fetch -q
  check 'shows "↑1 ↓1" after fetch' shows "main → origin/main ↑1 ↓1"
}

sc_branch_feature() {
  committed
  git checkout -q -b feature
  start
  check 'shows "feature (no upstream)"' shows "feature (no upstream)"
}

sc_branch_detached() {
  committed
  git checkout -q --detach
  start
  check 'shows "HEAD (no branch) (no upstream)"' shows "HEAD (no branch) (no upstream)"
  check "shows the last commit" shows "$(git log -1 --format='%h init commit')"
}

sc_branch_no_commits() {
  fresh
  start
  check 'shows "main (no upstream)"' shows "main (no upstream)"
  check 'shows "no commits yet"' shows "no commits yet"
}

sc_branch_nested() {
  committed
  with_wiki
  start
  local outer wiki
  outer=$(git log -1 --format='%h ignore wiki')
  wiki=$(git -C wiki log -1 --format='%h add home')
  check "branch lines in order" [ "$(branch_rows)" = "$(printf '%s\n' "main (no upstream)" "$outer" "wiki/ master (no upstream)" "$wiki")" ]
}

# ---------- whole view ----------

sc_live() {
  committed
  echo x >>a.txt && echo x >>b.txt
  start
  select_file a.txt
  echo live-edit >>a.txt
  check "appended line within 1 s" shows "+live-edit" 1
  echo n >new.txt
  check "new file within 1 s" shows "?? new.txt" 1
  git add -A && git commit -qm all
  check "commit within 1 s" shows "Changes (0)" 1
  git reset -q --soft HEAD~1
  check "soft reset within 1 s" shows "M· a.txt" 1
  git checkout -q -b feature
  check "checkout within 1 s" shows "feature (no upstream)" 1
}

sc_live_fetch() {
  committed
  with_remote
  start
  git clone -q "$WORK/remote$N.git" "$WORK/other$N"
  (cd "$WORK/other$N" && echo o >o.txt && git add o.txt && git commit -qm other && git push -q)
  git fetch -q
  check "↓1 within 1 s" shows "↓1" 1
}

sc_live_worktree() {
  committed
  git worktree add -q -b linked "$WORK/linked$N" && cd "$WORK/linked$N" || return
  echo x >>a.txt
  start
  shows "·M a.txt"
  git add a.txt
  check "git add within 1 s" shows "M· a.txt" 1
  git restore --staged a.txt
  check "unstage within 1 s" shows "·M a.txt" 1
  git checkout -q -b feature
  check "checkout within 1 s" shows "feature (no upstream)" 1
  git add a.txt
  shows "M· a.txt"
  git commit -qm all
  check "commit within 1 s" shows "Changes (0)" 1
}

sc_keeps_selection() {
  committed
  echo x >>a.txt && echo x >>b.txt
  start
  select_file b.txt
  echo d >d.txt
  shows "?? d.txt"
  check "b.txt stays selected" stays_selected b.txt
}

sc_nearest() {
  committed
  echo x >>a.txt && echo x >>b.txt && echo x >>c.txt
  start
  select_file b.txt
  git checkout -q -- b.txt
  check "c.txt selected" selected c.txt
}

sc_steady_writer() {
  committed
  start
  (for _ in $(seq 150); do echo w >>a.txt; sleep 0.02; done) &
  local writer=$!
  sleep 0.5
  echo n >new.txt
  check "new.txt within 1 s" shows "?? new.txt" 1
  kill "$writer" 2>/dev/null
  wait "$writer" 2>/dev/null
}

sc_ignored_writes() {
  committed
  printf 'build/\n' >.gitignore && git add .gitignore && git commit -qm ignore
  mkdir build
  start
  sleep 1
  : >"$WORK/git.log"
  for _ in $(seq 60); do echo x >>build/out.log; sleep 0.05; done
  check "no git status runs" [ ! -s "$WORK/git.log" ]
}

sc_slow_git() {
  committed
  echo x >>a.txt && echo x >>b.txt
  GIT_DELAY=0.5 start
  shows "·M b.txt" 5
  select_file a.txt
  sleep 1.5
  keys j
  check "b.txt selected within 100 ms" selected b.txt 0.1
  check "b.txt diff once git answers" shows "diff --git a/b.txt b/b.txt" 3
}

top_line_starts_with() { [[ "$(screen | head -1)" == "$1"* ]]; }
sc_sidebar() {
  committed
  echo x >>a.txt && echo x >>b.txt
  start
  select_file a.txt
  keys s
  check "diff pane starts at the left edge" within 3 top_line_starts_with "┌ a.txt ─"
  check "no file list" still_lacks "Changes ("
  check "no branch panel" still_lacks "┌ Branch"
  keys s
  check "file list is back" shows "Changes (2)"
  check "branch panel is back" shows "┌ Branch"
  check "a.txt stays selected" stays_selected a.txt
}

sc_sidebar_hidden_keys() {
  committed
  echo x >>a.txt && echo x >>b.txt
  start
  select_file a.txt
  keys s j
  check "diff of b.txt shown" shows "diff --git a/b.txt b/b.txt"
  keys Space
  check "status line says staged b.txt" shows "staged b.txt"
  check "git agrees" git_status_is "M  b.txt" b.txt
}

sc_nvim_edit() {
  committed
  echo x >>a.txt
  start
  select_file a.txt
  keys e
  check "nvim opens a.txt" in_nvim a.txt
  keys G o from-nvim Escape ":wq" Enter
  check "lazydiff is back with the edit" shows "+from-nvim" 5
}

sc_nvim_return() {
  committed
  echo x >>a.txt
  start
  select_file a.txt
  keys e
  in_nvim a.txt
  echo z >zz.txt
  sleep 0.3
  keys ":q" Enter
  check "zz.txt shown on return" shows "?? zz.txt" 3
}

zed_log_is() { [ "$(cat "$WORK/zed.log" 2>/dev/null)" = "$1" ]; }

sc_zed() {
  committed
  start
  rm -f "$WORK/zed.log"
  keys o
  local root
  root=$(git rev-parse --show-toplevel)
  check "status line says opened" shows "opened $root in Zed"
  check "zed asked to open the root" within 3 zed_log_is "$root"
  keys j
  check "still responds" still_lacks "lazydiff exited"
}

sc_quit() {
  local key=$1
  committed
  start
  keys "$key"
  check "$key exits 0" shows "lazydiff exited 0"
  check "$key leaves echo on" bash -c "tmux -L '$SOCKET' capture-pane -p -t app | grep -qx echo"
}
sc_quit_q() { sc_quit q; }
sc_quit_esc() { sc_quit Escape; }
sc_quit_ctrl_c() { sc_quit C-c; }

sc_outside_repo() {
  local dir="$WORK/notrepo"
  mkdir -p "$dir"
  local out code
  out=$(cd "$dir" && "$BIN" 2>&1)
  code=$?
  check "prints the error" [ "$out" = "lazydiff: $dir is not inside a git repository" ]
  check "exits 1" [ "$code" -eq 1 ]
}

# ---------- nested repositories ----------

sc_nested_sections() {
  committed
  with_wiki
  echo x >>a.txt
  echo more >>wiki/Home.md && echo new >wiki/new.md
  start
  check 'titled "Changes (3)"' shows "Changes (3)"
  check "rows in order" rows_are "·M a.txt" "wiki/" "·M Home.md" "?? new.md"
}

sc_nested_clean() {
  committed
  with_wiki
  echo x >>a.txt
  start
  shows "·M a.txt"
  check 'only "·M a.txt"' rows_are "·M a.txt"
}

sc_nested_skip_header() {
  committed
  with_wiki
  echo x >>a.txt && echo more >>wiki/Home.md
  start
  select_file a.txt
  keys j
  check "wiki/Home.md selected" selected wiki/Home.md
  check "wiki diff shown" shows "+more"
}

sc_nested_click_header() {
  committed
  with_wiki
  echo x >>a.txt && echo more >>wiki/Home.md
  start
  select_file a.txt
  click 3 3
  check "a.txt stays selected" stays_selected a.txt
}

sc_nested_actions() {
  committed
  with_wiki
  echo more >>wiki/Home.md
  start
  local outer_before
  outer_before=$(git status --short)
  select_file wiki/Home.md
  keys Space
  check "Space stages in wiki" bash -c "sleep 0.5; [ \"\$(git -C wiki status --short)\" = 'M  Home.md' ]"
  keys Space && shows "·M Home.md"
  keys d
  check "prompt names wiki/Home.md" shows "Discard all changes to wiki/Home.md? y/n"
  keys y
  check "discard restores Home.md" bash -c "sleep 0.6; [ -z \"\$(git -C wiki status --short)\" ]"
  echo more >>wiki/Home.md
  select_file wiki/Home.md
  keys y 2 && shows "copied wiki/Home.md"
  check "copies wiki/Home.md" clipboard_is wiki/Home.md
  keys e
  check "nvim opens wiki/Home.md" in_nvim wiki/Home.md
  keys ":q" Enter
  shows "Changes ("
  check "outer status unchanged" [ "$(git status --short)" = "$outer_before" ]
}

sc_nested_which() {
  local folder=$1 ignore=$2 shown=$3
  committed
  [ -n "$ignore" ] && printf '%s\n' "$ignore" >.gitignore && git add .gitignore && git commit -qm ignore
  mkdir -p "$folder"
  git -C "$folder" init -q -b main
  echo a >"$folder/a.md" && git -C "$folder" add . && git -C "$folder" commit -qm a
  echo b >>"$folder/a.md"
  echo x >>a.txt
  start
  shows "·M a.txt"
  if [ "$shown" = yes ]; then
    check "$folder section shown" rows_are "·M a.txt" "$folder" "·M a.md"
  else
    check "$folder section not shown" rows_are "·M a.txt"
  fi
}
sc_nested_wiki() { sc_nested_which wiki/ wiki/ yes; }
sc_nested_dot_wiki() { sc_nested_which .wiki/ .wiki/ yes; }
sc_nested_notes() { sc_nested_which notes/ "" yes; }
sc_nested_build() { sc_nested_which build/src/ build/ no; }
sc_nested_node_modules() { sc_nested_which node_modules/pkg/ node_modules/ no; }

sc_nested_not_untracked() {
  committed
  git init -q -b main notes
  echo a >notes/a.md
  start
  shows "notes/"
  check 'no "?? notes/"' still_lacks "?? notes/"
}

sc_nested_live() {
  committed
  with_wiki
  start
  echo live-edit >>wiki/Home.md
  check "wiki change within 1 s" shows "·M Home.md" 1
}

sc_nested_restart() {
  committed
  echo x >>a.txt
  start
  git init -q -b main notes && echo a >notes/a.md
  check "no notes/ section while running" still_lacks "?? a.md"
  keys q && shows "lazydiff exited"
  start
  check "notes/ section after restart" shows "?? a.md"
}

# Not a spec scenario: two repositories with a file of the same name must not be confused.
sc_nested_same_name() {
  committed
  with_wiki
  echo r >README.md && git add README.md && git commit -qm readme && echo outer >>README.md
  echo r >wiki/README.md && git -C wiki add README.md && git -C wiki commit -qm readme && echo inner >>wiki/README.md
  start
  select_file wiki/README.md
  check "wiki/README.md shows the wiki's diff" shows "+inner"
  check "and not the outer diff" still_lacks "+outer"
  keys Space
  check "Space stages only in wiki" bash -c "sleep 0.5; [ \"\$(git -C wiki status --short)\" = 'M  README.md' ] && [ \"\$(git status --short README.md)\" = ' M README.md' ]"
  check "wiki/README.md stays selected" selected wiki/README.md
  keys d
  check "prompt names wiki/README.md" shows "Discard all changes to wiki/README.md? y/n"
  keys n
  keys y 2 && shows "copied wiki/README.md"
  check "copies wiki/README.md" clipboard_is wiki/README.md
  select_file README.md
  check "README.md shows the outer diff" shows "+outer"
}

# ---------- run ----------

run "file list: each kind of change is listed with its status" sc_status_codes
run "file list: a clean work tree shows an empty list" sc_clean
run "file list: j moves down" sc_key_j
run "file list: Down moves down" sc_key_down
run "file list: k moves up" sc_key_k
run "file list: Up moves up" sc_key_up
run "file list: clicking a file selects it" sc_click_file
run "file list: clicking a scrolled list selects the file I see" sc_click_scrolled
run "file list: clicking outside the file rows keeps the selection" sc_click_outside
run "file list: Space stages and unstages" sc_space_toggles
run "file list: unstaging a staged rename unstages both sides" sc_space_rename
run "file list: unstaging works before the first commit" sc_space_no_commits
run "file list: Enter does not stage" sc_enter_no_stage
run "file list: each folder has one row above its files" sc_folders
run "file list: a renamed file shows its old name" sc_folder_renames
run "file list: the selection skips folders" sc_folder_skip
run "file list: clicking a folder keeps the selection" sc_folder_click
run "file list: going back to the first file shows its folder" sc_folder_scroll_back
run "file list: the name's color shows how much is staged" sc_name_colors
run "file list: the selected file keeps its status colors" sc_selected_colors
run "discard: d asks before it discards" sc_discard_asks
run "discard: y makes the file match HEAD again" sc_discard_kinds
run "discard: a staged rename restores the old file" sc_discard_rename
run "discard: a staged rename keeps a new file that has the old name" sc_discard_rename_reused_name
run "discard: a copy keeps the changes to its source" sc_discard_copy
run "discard: works before the first commit" sc_discard_no_commits
run "discard: any key other than y keeps the changes" sc_discard_other_keys
run "discard: the mouse does nothing while the prompt is open" sc_discard_mouse
run "discard: y discards the file the prompt names" sc_discard_named_file
run "discard: y discards the file as it is when I confirm" sc_discard_current_state
run "discard: Ctrl-d still scrolls the diff" sc_ctrl_d_scrolls
run "copy: 1 copies the file name" sc_copy_1
run "copy: j Enter copies the relative path" sc_copy_j_enter
run "copy: 3 copies the absolute path" sc_copy_3
run "copy: k Enter copies the file name" sc_copy_k_enter
run "copy: closing the menu without copying" sc_copy_close
run "copy: the mouse does nothing while the menu is open" sc_copy_mouse
run "diff pane: staged and unstaged changes together" sc_diff_lines
run "diff pane: a partly staged file marks the lines that are not staged" sc_diff_marks
run "diff pane: staged changes that the work tree no longer has are listed first" sc_diff_staged_but_gone
run "diff pane: nothing is listed first when the work tree has every staged change" sc_diff_all_staged_kept
run "diff pane: a file that is not partly staged has no marks" sc_diff_no_marks
run "diff pane: lines are colored by kind" sc_diff_colors
run "diff pane: scroll keys" sc_scroll_keys
run "diff pane: the mouse wheel scrolls wherever the pointer is" sc_wheel
run "diff pane: selecting another file shows its diff from the top" sc_select_resets_scroll
run "branch panel: upstream, ahead and behind" sc_branch_upstream
run "branch panel: new branch with no upstream" sc_branch_feature
run "branch panel: detached HEAD" sc_branch_detached
run "branch panel: no commits yet" sc_branch_no_commits
run "branch panel: a nested repository's branch is shown" sc_branch_nested
run "view: changes from another program appear within 1 s" sc_live
run "view: a fetch shows behind within 1 s" sc_live_fetch
run "view: git commands in a linked worktree appear within 1 s" sc_live_worktree
run "view: the selected file stays selected when other files change" sc_keeps_selection
run "view: the nearest file is selected when the selected file stops changing" sc_nearest
run "view: a change appears while another program keeps writing" sc_steady_writer
run "view: writes to ignored files do not refresh" sc_ignored_writes
run "view: keys respond while git is slow" sc_slow_git
run "view: s hides and shows the sidebar" sc_sidebar
run "view: file keys work while the sidebar is hidden" sc_sidebar_hidden_keys
run "view: e edits the selected file in nvim" sc_nvim_edit
run "view: changes made while nvim is open appear on return" sc_nvim_return
run "view: o opens the repository in Zed" sc_zed
run "view: q quits" sc_quit_q
run "view: Esc quits" sc_quit_esc
run "view: Ctrl-c quits" sc_quit_ctrl_c
run "view: starting outside a git repository" sc_outside_repo
run "nested: each repository has its own section" sc_nested_sections
run "nested: a clean nested repository has no section" sc_nested_clean
run "nested: the selection skips the header" sc_nested_skip_header
run "nested: clicking a header keeps the selection" sc_nested_click_header
run "nested: acting on a nested file acts inside that repository" sc_nested_actions
run "nested: wiki/ ignored counts" sc_nested_wiki
run "nested: .wiki/ ignored counts" sc_nested_dot_wiki
run "nested: notes/ not ignored counts" sc_nested_notes
run "nested: build/src/ under an ignored folder does not count" sc_nested_build
run "nested: node_modules/pkg/ under an ignored folder does not count" sc_nested_node_modules
run "nested: a nested repository is not also an untracked folder" sc_nested_not_untracked
run "nested: a change in a nested repository appears within 1 s" sc_nested_live
run "nested: a repository created while running shows after a restart" sc_nested_restart
run "nested: files of the same name in two repositories are not confused" sc_nested_same_name

echo
echo "$PASSED passed, ${#FAILED[@]} failed"
[ ${#FAILED[@]} -eq 0 ]
