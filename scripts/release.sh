#!/bin/sh
set -eu

fail() {
  echo "release: $*" >&2
  exit 1
}

scripts=$(cd "$(dirname "$0")" && pwd)
branch=release/next
tries=${RELEASE_TRIES:-5}
pause=${RELEASE_PAUSE:-10}

version_of() {
  sed -n 's/^version = "\(.*\)"$/\1/p'
}

tagged() {
  git rev-parse -q --verify "refs/tags/$1^{commit}"
}

over() {
  echo "release: $1"
  pr=$(gh pr list --head "$branch" --state open --json url --jq '.[0].url // empty')
  [ -z "$pr" ] || gh pr close "$pr" --delete-branch
  exit 0
}

prepare() {
  git fetch -q --tags origin main
  base=$(git rev-parse origin/main)
  current=$(git show "$base:Cargo.toml" | version_of)
  if ! last=$(tagged "v$current"); then
    over "v$current is being delivered and holds everything on main"
  fi
  subjects=$(git log --no-merges --format='- %s' "$last..$base" | grep -v '^- chore(release): ' || true)
  if [ -z "$subjects" ]; then
    over "v$current already holds everything on main"
  fi
  next=$(git log --no-merges --format='%x1f%s%n%b' "$last..$base" | sh "$scripts/version.sh" "$current")
  tag="v$next"
  ! tagged "$tag" >/dev/null || fail "tag $tag already exists; find out which delivery made it"
  git checkout -q -B "$branch" "$base"
  sed "s/^version = \".*\"$/version = \"$next\"/" Cargo.toml >Cargo.toml.next
  mv Cargo.toml.next Cargo.toml
  cargo update --workspace --quiet
  git add Cargo.toml Cargo.lock
  git commit -q -m "chore(release): $tag" -m "$subjects"
  git push -q --force origin "$branch"
  pr=$(gh pr list --head "$branch" --state open --json url --jq '.[0].url // empty')
  if [ -n "$pr" ]; then
    gh pr edit "$pr" --title "chore(release): $tag" --body "$subjects" >/dev/null
  else
    pr=$(gh pr create --base main --head "$branch" --title "chore(release): $tag" --body "$subjects")
  fi
}

at=0
while :; do
  prepare
  sleep "$pause"
  git fetch -q origin main
  if [ "$(git rev-parse origin/main)" = "$base" ] &&
    gh pr merge "$pr" --merge --match-head-commit "$(git rev-parse HEAD)"; then
    break
  fi
  at=$((at + 1))
  [ "$at" -lt "$tries" ] || fail "$pr could not be merged after $tries tries; merge it by hand or run this workflow again"
done

merged=$(gh pr view "$pr" --json mergeCommit --jq .mergeCommit.oid)
[ -n "$merged" ] || fail "GitHub did not say which commit merged $pr; run this workflow again"
git fetch -q --tags origin main
git tag -a "$tag" -m "$tag" -m "$subjects" "$merged"
git push -q origin "refs/tags/$tag"
git push -q origin --delete "$branch" 2>/dev/null || true
gh workflow run release.yml --ref main -f tag="$tag" -f latest=true
echo "released $tag through $pr"
