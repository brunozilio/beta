#!/bin/sh
set -eu

base=${1:?usage: versioned.sh <base ref>}

version() {
  git show "$1:Cargo.toml" | sed -n 's/^version = "\(.*\)"$/\1/p'
}

before=$(version "$base")
after=$(version HEAD)
if [ "$before" = "$after" ]; then
  echo "the pull request must change the version ($after): deliver it with make deliver from the worktree" >&2
  exit 1
fi
if git rev-parse -q --verify "refs/tags/v$after" >/dev/null; then
  echo "v$after is already tagged: rebase on main and run make deliver again" >&2
  exit 1
fi
echo "version $before -> $after"
