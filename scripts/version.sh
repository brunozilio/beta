#!/bin/sh
set -eu

fail() {
  echo "version: $*" >&2
  exit 1
}

current=${1:-}
printf '%s\n' "$current" | grep -Eq '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' || fail "usage: version.sh MAJOR.MINOR.PATCH < commits; '$current' is not one"

log=$(cat)
separator=$(printf '\037')
headers=$(printf '%s\n' "$log" | sed -n "s/^$separator//p")
[ -n "$headers" ] || fail "no commit to take the version from: give the commits of the change, each subject after a unit separator, on standard input"

level() {
  if printf '%s\n' "$headers" | grep -Eq '^[a-z]+(\([a-z0-9-]+\))?!:' || printf '%s\n' "$log" | grep -Eq '^BREAKING[ -]CHANGE:'; then
    echo breaking
  elif printf '%s\n' "$headers" | grep -Eq '^feat(\([a-z0-9-]+\))?:'; then
    echo minor
  else
    echo patch
  fi
}

bump=${BUMP:-$(level)}
part() {
  printf '%s\n' "$current" | cut -d. -f"$1"
}
major=$(part 1)
minor=$(part 2)
patch=$(part 3)

if [ "$bump" = breaking ]; then
  if [ "$major" -eq 0 ]; then bump=minor; else bump=major; fi
fi

case "$bump" in
  major) echo "$((major + 1)).0.0" ;;
  minor) echo "$major.$((minor + 1)).0" ;;
  patch) echo "$major.$minor.$((patch + 1))" ;;
  *) fail "BUMP must be major, minor or patch, not '$bump'" ;;
esac
