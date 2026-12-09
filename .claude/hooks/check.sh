#!/bin/sh
input=$(cat)
[ "$(printf '%s' "$input" | jq -r '.stop_hook_active // false')" = "true" ] && exit 0
git -C "${CLAUDE_PROJECT_DIR:-.}" worktree list --porcelain 2>/dev/null | sed -n 's/^worktree //p' | while read -r tree; do
  [ -f "$tree/Makefile" ] || continue
  [ -n "$(git -C "$tree" status --porcelain)" ] || continue
  if ! output=$(make -C "$tree" check 2>&1); then
    printf '%s\n' "$output" | grep -v ' \.\.\. ok$' | tail -40 >&2
    echo "make check failed in $tree; fix it before finishing." >&2
    exit 2
  fi
done
