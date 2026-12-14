#!/bin/sh
file=$(jq -r '.tool_input.file_path // empty')
main=$(git -C "${CLAUDE_PROJECT_DIR:-.}" worktree list --porcelain 2>/dev/null | sed -n '1s/^worktree //p')
[ -n "$main" ] || exit 0
case "$file" in
  "$main"/.claude/worktrees/*) exit 0 ;;
  "$main"/.claude/settings.local.json) exit 0 ;;
  "$main"/*)
    echo "This file is in the main checkout. Work in a worktree: git worktree add .claude/worktrees/<name> -b <branch> main, edit there, merge into main, then remove the worktree." >&2
    exit 2
    ;;
esac
exit 0
