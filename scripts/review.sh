#!/bin/sh
set -eu

scripts=$(cd "$(dirname "$0")" && pwd)
folder=$(git rev-parse --path-format=absolute --git-common-dir)
head=$(git rev-parse HEAD)
if [ "${1:-}" != alone ]; then
  mkdir -p "$folder/reviews"
  one="$folder/reviews/$head.lock"
  if command -v lockf >/dev/null; then
    exec lockf -k "$one" sh "$scripts/review.sh" alone
  fi
  exec flock -o "$one" sh "$scripts/review.sh" alone
fi

branch=$(git symbolic-ref --short HEAD)
log="$folder/reviews.tsv"
reader=$(git config deliver.reviewer || true)
wait_seconds=${REVIEW_WAIT:-600}
most=${REVIEW_BYTES:-400000}
rounds=${REVIEW_ROUNDS:-3}
points="$folder/reviews/$head"
why=$(printf '%s' "${DELIVER_WHY:-}" | tr -s '[:space:]' ' ' | sed 's/^ //; s/ $//')

say() { echo "review: $*"; }

noted() {
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$(date +%s)" "$branch" "$head" "$1" "$2" "$3" "$4" "${5:-}" >>"$log"
}

skipped() {
  say "$1; delivering without a second reader"
  noted "$2" 0 0 0
  exit 0
}

outcome_of_head() {
  [ -f "$log" ] || return 0
  awk -F '\t' -v head="$head" '$3 == head && ($4 == "clean" || $4 == "serious" || $4 == "dismissed") { last = $4 } END { print last }' "$log"
}

stops() {
  [ -f "$log" ] || { echo 0; return 0; }
  git rev-list origin/main..HEAD >"$work/own"
  awk -F '\t' 'NR == FNR { own[$1] = 1; next } $4 == "serious" && ($3 in own) && !seen[$3]++ { count++ } END { print count + 0 }' "$work/own" "$log"
}

held() {
  say "fix what is real, commit and run make deliver again; when every serious point left is wrong or accepted, say why: make deliver DELIVER_WHY='<the reason>'" >&2
  exit 1
}

case "$(outcome_of_head)" in
clean | dismissed) exit 0 ;;
serious)
  if [ -n "$why" ]; then
    noted dismissed "$(grep -c '^- SERIOUS ' "$points" 2>/dev/null || true)" 0 0 "$why"
    say "the serious points left are dismissed: $why"
    exit 0
  fi
  if [ -f "$points" ]; then
    cat "$points"
    say "this commit was read and its serious points are still open" >&2
    held
  fi
  ;;
esac
if [ "${DELIVER_REVIEW:-yes}" = no ]; then skipped "DELIVER_REVIEW is no" refused; fi
if [ -z "$reader" ]; then skipped "no reader is set (git config deliver.reviewer <command>)" unset; fi
command -v jq >/dev/null || skipped "jq is not installed" unset

git fetch -q origin main 2>/dev/null || true
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git diff origin/main...HEAD -- . ':(exclude)*.lock' ':(exclude)*package-lock.json' ':(exclude,glob)**/vendor/**' >"$work/diff"
if [ ! -s "$work/diff" ]; then exit 0; fi
if [ "$(stops)" -ge "$rounds" ]; then
  say "read $rounds times already; delivering with the last fixes unread"
  noted spent 0 0 0
  exit 0
fi
if [ "$(wc -c <"$work/diff")" -gt "$most" ]; then skipped "the change is over $most bytes; split it to have it read" large; fi

{
  cat "$scripts/review.md"
  git log --no-merges --format='- %s' origin/main..HEAD
  echo "<diff>"
  cat "$work/diff"
  echo "</diff>"
} >"$work/asked"

began=$(date +%s)
set +m
apart=setsid
if ! command -v setsid >/dev/null; then
  apart=
  set -m
fi
$apart sh -c "exec $reader" <"$work/asked" >"$work/answer" 2>"$work/errors" &
reading=$!
set +m
while kill -0 "$reading" 2>/dev/null; do
  if [ $(($(date +%s) - began)) -ge "$wait_seconds" ]; then
    kill -- "-$reading" 2>/dev/null || kill "$reading" 2>/dev/null || true
    sleep 1
    kill -9 -- "-$reading" 2>/dev/null || kill -9 "$reading" 2>/dev/null || true
    wait "$reading" 2>/dev/null || true
    skipped "the reader took more than $wait_seconds seconds" late
  fi
  sleep 1
done
wait "$reading" || skipped "the reader failed: $(tail -n 1 "$work/errors")" failed

found='select(type == "object") | .findings | select(type == "array" and all(.[]; type == "object" and (.title | type == "string") and (.serious | type == "boolean")))'
jq -ces "last | $found" "$work/answer" >"$work/findings" 2>/dev/null || skipped "the reader's answer could not be read" unread

if [ "$(git rev-parse HEAD)" != "$head" ]; then
  say "$branch got a commit while it was read; run make deliver again" >&2
  exit 1
fi

serious=$(jq '[.[] | select(.serious)] | length' "$work/findings")
minor=$(jq '[.[] | select(.serious | not)] | length' "$work/findings")
took=$(($(date +%s) - began))
jq -r '.[] | "- \(if .serious then "SERIOUS" else "minor" end) \(.path // "?"):\(.line // "?") \(.title)\n  \(.detail // "")"' "$work/findings" >"$work/points"
cat "$work/points"

if [ "$serious" -eq 0 ]; then
  noted clean 0 "$minor" "$took"
  say "read in $took seconds, nothing serious"
  exit 0
fi
cp "$work/points" "$points"
noted serious "$serious" "$minor" "$took"
say "$serious serious points in read $(stops) of $rounds; prove each one" >&2
held
