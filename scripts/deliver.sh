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

refresh() {
  fetch --tags
  if git merge-base --is-ancestor HEAD origin/main; then
    return 0
  fi
  if ! git merge-base --is-ancestor origin/main HEAD; then
    if ! git merge -q --no-edit -m "chore: merge origin/main" origin/main; then
      git checkout -q --theirs Cargo.toml Cargo.lock
      git add Cargo.toml Cargo.lock
      [ -z "$(git diff --name-only --diff-filter=U)" ] || fail "merging origin/main into $branch left conflicts outside the version: resolve them, commit and run make deliver again"
      git commit -q --no-edit -m "chore: merge origin/main"
    fi
  fi
  base=$(git show origin/main:Cargo.toml | version_of)
  ours=$(version_of <Cargo.toml)
  newer=$(printf '%s\n%s\n' "$base" "$ours" | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)
  if [ "$ours" = "$base" ] || [ "$newer" != "$ours" ] || git rev-parse -q --verify "refs/tags/v$ours" >/dev/null; then
    own=$(git log --no-merges --format='%x1f%s%n%b' origin/main..HEAD | grep -v "^$(printf '\037')chore(release): " || true)
    next=$(printf '%s\n' "$own" | sh "$scripts/version.sh" "$base")
    sed "s/^version = \".*\"$/version = \"$next\"/" Cargo.toml >Cargo.toml.next
    mv Cargo.toml.next Cargo.toml
    cargo update --workspace --offline --quiet
    git add Cargo.toml Cargo.lock
    git commit -q -m "chore(release): v$next" -m "$(git log --no-merges --format='- %s' origin/main..HEAD | grep -v '^- chore(release): ')"
    echo "deliver: main moved to $base, so $branch now delivers v$next"
  fi
}

finish() {
  merged=$(gh pr view "$pr" --json mergeCommit --jq .mergeCommit.oid)
  [ -n "$merged" ] || fail "$pr names no merge commit; check it on GitHub and run make deliver again"
  notes=$(git log -1 --format=%b --grep='^chore(release): ' "$branch")
  fetch
  tag="v$(git show "$merged:Cargo.toml" | version_of)"
  [ "$tag" != v ] || fail "the merge commit $merged of $pr holds no version in Cargo.toml, so nothing was tagged"
  ! git rev-parse -q --verify "refs/tags/$tag" >/dev/null || fail "tag $tag already exists, so the merge commit $merged of $pr was not tagged; compare the two before tagging by hand"
  git -C "$main" tag -a "$tag" -m "$tag" -m "$notes" "$merged"
  git -C "$main" push -q origin "refs/tags/$tag"
  git -C "$main" merge -q --ff-only origin/main 2>/dev/null ||
    echo "deliver: the main checkout's main has commits origin/main lacks, so it was not moved; put them on a branch and deliver them" >&2

  cd "$main"
  git worktree remove "$tree"
  git branch -q -D "$branch"
  echo "delivered $tag through $pr"
}

checked() {
  tries=0
  while :; do
    if seen=$(gh pr checks "$pr" "$@" --watch 2>&1); then
      return 0
    fi
    case "$seen" in
      *"no required checks reported"* | *"no checks reported"*) ;;
      *) fail "a check did not pass on $pr: fix it on $branch, commit and run make deliver again. gh said: $seen" ;;
    esac
    tries=$((tries + 1))
    [ "$tries" -lt 6 ] || return 1
    sleep 10
  done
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
  refresh
  git push -q origin "$branch"
fi

tag="v$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
if [ "${DELIVER_MERGE:-yes}" = no ]; then
  echo "deliver: $pr opened for $tag and left for review; once someone merges it, run make deliver again to tag it and clean up"
  exit 0
fi
echo "deliver: $pr opened for $tag; it merges once the required checks pass"
if ! gh pr merge "$pr" --auto --merge >/dev/null 2>&1; then
  checked --required || checked || fail "$pr reports no checks, so nothing shows it is safe to merge: merge it yourself once it is reviewed, then run make deliver again to tag it"
  state=$(gh pr view "$pr" --json state --jq .state)
  [ "$state" = MERGED ] || gh pr merge "$pr" --merge >/dev/null
fi

waited=0
while :; do
  state=$(gh pr view "$pr" --json state --jq .state)
  [ "$state" != MERGED ] || break
  [ "$state" != CLOSED ] || fail "$pr was closed without merging; the worktree $tree stays"
  status=$(gh pr view "$pr" --json mergeStateStatus --jq .mergeStateStatus)
  if [ "$status" = BEHIND ] || [ "$status" = DIRTY ]; then
    state=$(gh pr view "$pr" --json state --jq .state)
    [ "$state" != MERGED ] || break
    refresh
    git push -q origin "$branch"
    sleep 15
    continue
  fi
  checks=$(gh pr checks "$pr" --required 2>/dev/null || true)
  if printf '%s\n' "$checks" | cut -f2 | grep -qx fail; then
    fail "a required check failed on $pr: fix it on $branch, commit and run make deliver again"
  fi
  [ "$waited" -lt "$wait_seconds" ] || fail "$pr is still open after $wait_seconds seconds: run make deliver again to keep waiting"
  sleep 15
  waited=$((waited + 15))
done

finish
