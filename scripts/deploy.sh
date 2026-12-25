#!/bin/sh
set -eu

unset $(git rev-parse --local-env-vars) MAKEFLAGS MFLAGS MAKELEVEL
main=$1
cd "$main"
folder=$(git rev-parse --absolute-git-dir)

if [ "${2:-}" != alone ]; then
  if command -v lockf >/dev/null; then
    exec lockf -k "$folder/deploy.lock" sh "$0" "$main" alone
  fi
  exec flock "$folder/deploy.lock" sh "$0" "$main" alone
fi

wait_seconds=${DEPLOY_WAIT:-1800}
pause=${DEPLOY_PAUSE:-15}
every=${DEPLOY_EVERY:-7200}
tried=
name=$(sed -n 's/^name = "\(.*\)"$/\1/p' brand.toml)
server=$(git config deploy.server)
key=$(git config --type=path deploy.key || true)
failed=0

say() {
  echo "$(date '+%Y-%m-%d %H:%M:%S') deploy: $*"
}

failure() {
  say "$*"
  failed=1
  if command -v osascript >/dev/null; then
    osascript -e "display notification \"$*\" with title \"$name deploy\"" >/dev/null 2>&1 || true
  fi
}

done_with() {
  [ "$(cat "$folder/$1" 2>/dev/null)" = "$2" ]
}

compile() {
  commit=$(git rev-parse HEAD)
  if [ "$commit" = "$tried" ] || done_with deploy.compiled "$commit"; then
    return 0
  fi
  tried=$commit
  say "make compile at $commit"
  if make compile; then
    echo "$commit" >"$folder/deploy.compiled"
    say "compiled $commit"
  else
    failure "make compile failed; see $folder/deploy.log"
  fi
}

released() {
  [ "$(gh release view "$1" --json isDraft --jq .isDraft 2>/dev/null)" = false ]
}

connect() {
  if [ -n "$key" ]; then set -- -i "$key" "$@"; fi
  ssh -o BatchMode=yes -o ConnectTimeout=20 -o ServerAliveInterval=15 "$@"
}

held() {
  tag="v$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
  next=$(($(cat "$folder/deploy.at" 2>/dev/null || echo 0) + every))
  if done_with deploy.served "$tag" || [ "$(date +%s)" -ge "$next" ]; then
    return 0
  fi
  say "the server was updated less than $((every / 60)) minutes ago; $tag and what follows it go together once they pass"
  while [ "$(date +%s)" -lt "$next" ]; do
    sleep "$pause"
    compile
  done
}

seen() {
  page=$(git config deploy.url || true)
  if [ -z "$page" ]; then return 0; fi
  tries=0
  while [ "$tries" -lt 5 ]; do
    if curl -fsSL -o /dev/null --max-time 10 "$page" && curl -fsSL --max-time 10 "${page%/}/api/me" | grep -q '"brand"'; then
      say "the page answers from outside"
      return 0
    fi
    tries=$((tries + 1))
    sleep "$pause"
  done
  failure "the server runs $tag but its page does not answer from outside; look at the proxy and the domain"
}

serve() {
  waited=0
  while :; do
    tag="v$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
    if done_with deploy.served "$tag"; then
      return 0
    fi
    if released "$tag"; then
      break
    fi
    if [ "$waited" -ge "$wait_seconds" ]; then
      failure "the release $tag was not published in $wait_seconds seconds, so the server was not updated"
      return 0
    fi
    sleep "$pause"
    waited=$((waited + pause))
  done
  say "$name cloud update to $tag on the server"
  if connect "$server" "VERSION=$tag UPDATE_NEWER=yes $name cloud update"; then
    echo "$tag" >"$folder/deploy.served"
    date +%s >"$folder/deploy.at"
    say "the server runs $tag or a newer release"
    seen
  else
    failure "$name cloud update failed on the server; see $folder/deploy.log"
  fi
}

compile
held
serve
exit "$failed"
