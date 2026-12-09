#!/bin/sh
file=$(jq -r '.tool_input.file_path // empty')
case "$file" in
  *.rs) [ -f "$file" ] && rustfmt --edition 2024 "$file" ;;
esac
exit 0
