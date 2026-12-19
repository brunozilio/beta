#!/bin/sh
input=$(cat)
[ "$(printf '%s' "$input" | jq -r '.stop_hook_active // false')" = "true" ] && exit 0
session=$(printf '%s' "$input" | jq -r '.session_id // empty')
cwd=$(printf '%s' "$input" | jq -r '.cwd // empty')
here=$(git -C "${cwd:-.}" rev-parse --absolute-git-dir 2>/dev/null)

own() {
  [ "$1" = "$here" ] && return 0
  [ -n "$session" ] && grep -qxF -- "$session" "$1/sessions" 2>/dev/null
}

fingerprint() {
  scratch=$(mktemp -d) || return 0
  cp "$2/index" "$scratch/index" 2>/dev/null
  GIT_INDEX_FILE="$scratch/index" git -C "$1" add -A 2>/dev/null &&
    GIT_INDEX_FILE="$scratch/index" git -C "$1" write-tree 2>/dev/null
  rm -rf "$scratch"
}

git -C "${CLAUDE_PROJECT_DIR:-.}" worktree list --porcelain 2>/dev/null | sed -n 's/^worktree //p' | while read -r tree; do
  [ -f "$tree/Makefile" ] || continue
  folder=$(git -C "$tree" rev-parse --absolute-git-dir) || continue
  own "$folder" || continue
  [ -n "$(git -C "$tree" status --porcelain)" ] || continue
  before=$(fingerprint "$tree" "$folder")
  [ -n "$before" ] && [ "$before" = "$(cat "$folder/checked" 2>/dev/null)" ] && continue
  if ! output=$(make -C "$tree" check 2>&1 </dev/null); then
    printf '%s\n' "$output" | grep -v ' \.\.\. ok$' | tail -40 >&2
    echo "make check failed in $tree; fix it before finishing." >&2
    exit 2
  fi
  [ "$before" = "$(fingerprint "$tree" "$folder")" ] && printf '%s\n' "$before" >"$folder/checked"
  true
done
