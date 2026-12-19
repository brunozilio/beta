#!/bin/sh
input=$(cat)
file=$(printf '%s' "$input" | jq -r '.tool_input.file_path // empty')
session=$(printf '%s' "$input" | jq -r '.session_id // empty')
[ -n "$file" ] || exit 0
case "$file" in
  *.rs) [ -f "$file" ] && rustfmt --edition 2024 "$file" ;;
esac
folder=$(git -C "$(dirname "$file")" rev-parse --absolute-git-dir 2>/dev/null) || exit 0
[ -n "$session" ] || exit 0
grep -qxF -- "$session" "$folder/sessions" 2>/dev/null || printf '%s\n' "$session" >>"$folder/sessions"
exit 0
