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
pause=${DELIVER_PAUSE:-15}

[ "$tree" != "$main" ] || fail "run it in the worktree of the change, not in the main checkout"
[ "$branch" != main ] || fail "run it on the branch of the change, not on main"
[ -z "$(git status --porcelain)" ] || fail "commit or discard the changes in $tree first"
[ "$(git -C "$main" symbolic-ref --short HEAD)" = main ] || fail "the main checkout is not on main"
[ -z "$(git -C "$main" status --porcelain --untracked-files=no)" ] || fail "the main checkout has uncommitted changes"
command -v gh >/dev/null || fail "install the GitHub CLI (gh) and sign in with gh auth login"

fetch() {
  for _ in 1 2 3 4 5; do
    git fetch -q "$@" origin main && return 0
    sleep 3
  done
  fail "git fetch origin main kept failing; check the network and run make deliver again"
}

version_of() {
  sed -n 's/^version = "\(.*\)"$/\1/p'
}

landed() {
  git merge-base --is-ancestor HEAD origin/main
}

unmerged() {
  git diff --name-only --diff-filter=U | grep -qx "$1"
}

settle_manifest() {
  line="version = \"$(git show origin/main:Cargo.toml | version_of)\""
  sides=$(mktemp -d)
  for stage in 1 2 3; do
    git show ":$stage:Cargo.toml" 2>/dev/null | sed "s/^version = \".*\"$/$line/" >"$sides/$stage"
  done
  if git merge-file -p "$sides/2" "$sides/1" "$sides/3" >"$sides/merged"; then
    mv "$sides/merged" Cargo.toml
    rm -rf "$sides"
    return 0
  fi
  rm -rf "$sides"
  fail "merging origin/main into $branch conflicts in Cargo.toml beyond the version line: resolve Cargo.toml keeping main's version and $branch's other edits, commit the merge and run make deliver again"
}

settle() {
  if unmerged Cargo.toml; then
    settle_manifest
    git add Cargo.toml
  fi
  lock=no
  if unmerged Cargo.lock; then
    git checkout -q --theirs Cargo.lock
    git add Cargo.lock
    lock=yes
  fi
  [ -z "$(git diff --name-only --diff-filter=U)" ] || fail "merging origin/main into $branch left conflicts outside the version: resolve them, commit and run make deliver again"
  if [ "$lock" = yes ]; then
    cargo update --workspace --offline --quiet
    git add Cargo.lock
  fi
}

refresh() {
  fetch --tags
  if landed; then
    return 0
  fi
  if ! git merge-base --is-ancestor origin/main HEAD; then
    if ! git merge -q --no-edit -m "chore: merge origin/main" origin/main; then
      settle
      git commit -q --no-edit -m "chore: merge origin/main"
    fi
  fi
  base=$(git show origin/main:Cargo.toml | version_of)
  ours=$(version_of <Cargo.toml)
  newer=$(printf '%s\n%s\n' "$base" "$ours" | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)
  if [ "$ours" = "$base" ] || [ "$newer" != "$ours" ] || git rev-parse -q --verify "refs/tags/v$ours" >/dev/null; then
    own=$(git log --no-merges --format='%x1f%s%n%b' origin/main..HEAD | grep -v "^$(printf '\037')chore(release): " || true)
    [ -n "$own" ] || fail "$branch has no commit of its own beyond origin/main, so there is nothing to version: check whether $pr already merged and run make deliver again"
    next=$(printf '%s\n' "$own" | sh "$scripts/version.sh" "$base")
    sed "s/^version = \".*\"$/version = \"$next\"/" Cargo.toml >Cargo.toml.next
    mv Cargo.toml.next Cargo.toml
    cargo update --workspace --offline --quiet
    git add Cargo.toml Cargo.lock
    git commit -q -m "chore(release): v$next" -m "$(git log --no-merges --format='- %s' origin/main..HEAD | grep -v '^- chore(release): ')"
    echo "deliver: main moved to $base, so $branch now delivers v$next"
  fi
}

update() {
  refresh
  landed || git push -q origin "$branch"
}

merge() {
  if gh pr merge "$pr" --auto --merge >/dev/null 2>&1; then
    return 0
  fi
  gh pr checks "$pr" --required --watch >/dev/null 2>&1 || fail "$pr could not be set to merge itself and its required checks did not pass, or none has reported yet: fix what failed on $branch and commit, or wait for them to start, then run make deliver again"
  gh pr merge "$pr" --merge >/dev/null
}

finish() {
  merged=$(gh pr view "$pr" --json mergeCommit --jq .mergeCommit.oid)
  fetch
  version=$(git show "$merged:Cargo.toml" | version_of)
  [ -n "$version" ] || fail "the merge commit $merged of $pr has no version in Cargo.toml: fetch origin and run make deliver again"
  tag="v$version"
  notes=$(git log -1 --format=%b --grep='^chore(release): ' "$merged")
  if tagged=$(git -C "$main" rev-parse -q --verify "refs/tags/$tag^{commit}"); then
    [ "$tagged" = "$merged" ] || fail "the tag $tag already points at $tagged, not at the merge commit $merged of $pr: find out which delivery made it before moving or deleting it, then run make deliver again"
  else
    git -C "$main" tag -a "$tag" -m "$tag" -m "$notes" "$merged"
  fi
  git -C "$main" push -q origin "refs/tags/$tag"
  git -C "$main" merge -q --ff-only origin/main 2>/dev/null ||
    echo "deliver: the main checkout's main has commits origin/main lacks, so it was not moved; put them on a branch and deliver them" >&2

  cd "$main"
  git worktree remove "$tree"
  git branch -q -D "$branch"
  echo "delivered $tag through $pr"
}

fetch --tags
head=$(git rev-parse HEAD)
pr=$(gh pr list --head "$branch" --state merged --json url,headRefOid --jq ".[] | select(.headRefOid == \"$head\") | .url" | head -n 1)
if [ -n "$pr" ]; then
  finish
  exit 0
fi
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
  update
fi

tag="v$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
if [ "${DELIVER_MERGE:-yes}" = no ]; then
  echo "deliver: $pr opened for $tag and left for review; once someone merges it, run make deliver again to tag it and clean up"
  exit 0
fi
echo "deliver: $pr opened for $tag; it merges once the required checks pass"
merge

waited=0
while :; do
  state=$(gh pr view "$pr" --json state --jq .state)
  [ "$state" != MERGED ] || break
  [ "$state" != CLOSED ] || fail "$pr was closed without merging; the worktree $tree stays"
  [ "$waited" -lt "$wait_seconds" ] || fail "$pr is still open after $wait_seconds seconds: run make deliver again to keep waiting"
  status=$(gh pr view "$pr" --json mergeStateStatus --jq .mergeStateStatus)
  if [ "$status" = BEHIND ] || [ "$status" = DIRTY ]; then
    state=$(gh pr view "$pr" --json state --jq .state)
    [ "$state" != MERGED ] || break
    update
    sleep "$pause"
    waited=$((waited + pause))
    continue
  fi
  checks=$(gh pr checks "$pr" --required 2>/dev/null || true)
  if printf '%s\n' "$checks" | cut -f2 | grep -qx fail; then
    fail "a required check failed on $pr: fix it on $branch, commit and run make deliver again"
  fi
  sleep "$pause"
  waited=$((waited + pause))
done

finish
