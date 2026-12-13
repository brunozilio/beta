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
wait_seconds=${DELIVER_WAIT:-2400}

[ "$tree" != "$main" ] || fail "run it in the worktree of the change, not in the main checkout"
[ "$branch" != main ] || fail "run it on the branch of the change, not on main"
[ -z "$(git status --porcelain)" ] || fail "commit or discard the changes in $tree first"
[ "$(git -C "$main" symbolic-ref --short HEAD)" = main ] || fail "the main checkout is not on main"
[ -z "$(git -C "$main" status --porcelain --untracked-files=no)" ] || fail "the main checkout has uncommitted changes"
command -v gh >/dev/null || fail "install the GitHub CLI (gh) and sign in with gh auth login"

git fetch -q --tags origin main
pr=$(gh pr list --head "$branch" --state open --json url --jq '.[0].url // empty')

if [ -z "$pr" ]; then
  git merge-base --is-ancestor origin/main HEAD || fail "rebase $branch on origin/main first"
  commits=$(git log --format='%x1f%s%n%b' origin/main..HEAD)
  [ -n "$commits" ] || fail "$branch has nothing to deliver"
  current=$(git show origin/main:Cargo.toml | sed -n 's/^version = "\(.*\)"$/\1/p')
  next=$(printf '%s\n' "$commits" | sh "$scripts/version.sh" "$current")
  tag="v$next"
  ! git rev-parse -q --verify "refs/tags/$tag" >/dev/null || fail "tag $tag already exists"
  notes=$(git log --format='- %s' origin/main..HEAD)
  subjects=$(git log --format='%s' origin/main..HEAD)
  sed "s/^version = \".*\"$/version = \"$next\"/" Cargo.toml >Cargo.toml.next
  mv Cargo.toml.next Cargo.toml
  cargo update --workspace --offline --quiet
  git add Cargo.toml Cargo.lock
  git commit -q -m "chore(release): $tag" -m "$notes"
  title=$subjects
  [ "$(printf '%s\n' "$subjects" | wc -l)" -eq 1 ] || title="chore(release): $tag"
  git push -q -u origin "$branch"
  pr=$(gh pr create --base main --head "$branch" --title "$title" --body "$notes")
else
  git push -q origin "$branch"
fi

tag="v$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
echo "deliver: $pr opened for $tag; it merges once the required checks pass"
gh pr merge "$pr" --auto --merge >/dev/null 2>&1 || gh pr merge "$pr" --merge >/dev/null

waited=0
while :; do
  state=$(gh pr view "$pr" --json state --jq .state)
  [ "$state" != MERGED ] || break
  [ "$state" != CLOSED ] || fail "$pr was closed without merging; the worktree $tree stays"
  checks=$(gh pr checks "$pr" --required 2>/dev/null || true)
  if printf '%s\n' "$checks" | cut -f2 | grep -qx fail; then
    fail "a required check failed on $pr: fix it on $branch, commit and run make deliver again"
  fi
  [ "$waited" -lt "$wait_seconds" ] || fail "$pr is still open after $wait_seconds seconds: run make deliver again to keep waiting"
  sleep 15
  waited=$((waited + 15))
done

merged=$(gh pr view "$pr" --json mergeCommit --jq .mergeCommit.oid)
notes=$(git log -1 --format=%b --grep='^chore(release): ' "$branch")
git fetch -q origin main
git -C "$main" tag -a "$tag" -m "$tag" -m "$notes" "$merged"
git -C "$main" push -q origin "refs/tags/$tag"
git -C "$main" merge -q --ff-only origin/main 2>/dev/null ||
  echo "deliver: the main checkout's main has commits origin/main lacks, so it was not moved; put them on a branch and deliver them" >&2

cd "$main"
git worktree remove "$tree"
git branch -q -D "$branch"
echo "delivered $tag through $pr"
