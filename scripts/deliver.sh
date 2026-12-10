#!/bin/sh
set -eu

fail() {
  echo "deliver: $*" >&2
  exit 1
}

scripts=$(cd "$(dirname "$0")" && pwd)
tree=$(git rev-parse --show-toplevel)
main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
branch=$(git symbolic-ref --short HEAD)

[ "$tree" != "$main" ] || fail "run it in the worktree of the change, not in the main checkout"
[ -z "$(git status --porcelain)" ] || fail "commit or discard the changes in $tree first"
[ "$(git -C "$main" symbolic-ref --short HEAD)" = main ] || fail "the main checkout is not on main"
[ -z "$(git -C "$main" status --porcelain --untracked-files=no)" ] || fail "the main checkout has uncommitted changes"

git fetch -q --tags origin main
git merge-base --is-ancestor origin/main HEAD || fail "rebase $branch on origin/main first"

commits=$(git log --format='%x1f%s%n%b' origin/main..HEAD)
[ -n "$commits" ] || fail "$branch has nothing to deliver"

current=$(git show origin/main:Cargo.toml | sed -n 's/^version = "\(.*\)"$/\1/p')
next=$(printf '%s\n' "$commits" | sh "$scripts/version.sh" "$current")
tag="v$next"
! git rev-parse -q --verify "refs/tags/$tag" >/dev/null || fail "tag $tag already exists"

notes=$(git log --format='- %s' origin/main..HEAD)
sed "s/^version = \".*\"$/version = \"$next\"/" Cargo.toml >Cargo.toml.next
mv Cargo.toml.next Cargo.toml
cargo update --workspace --offline --quiet
git add Cargo.toml Cargo.lock
git commit -q -m "chore(release): $tag" -m "$notes"

git -C "$main" merge -q --ff-only "$branch"
git -C "$main" tag -a "$tag" -m "$tag" -m "$notes"
git -C "$main" push -q --atomic origin main "refs/tags/$tag"

cd "$main"
git worktree remove "$tree"
git branch -q -d "$branch"
echo "delivered $tag ($current -> $next)"
