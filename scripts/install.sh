#!/bin/sh
set -eu

name="@name@"
repository="@repository@"
releases="${INSTALL_FROM:-https://github.com/$repository/releases}"
role="${1:-}"
domain="${2:-}"

say() { printf '%s\n' "$*"; }
fail() {
  printf '%s: %s\n' "$name" "$*" >&2
  exit 1
}
has() { command -v "$1" >/dev/null 2>&1; }

if [ "$(id -u)" = 0 ]; then sudo=""; else sudo="sudo"; fi

root() {
  if [ -z "$sudo" ]; then "$@"; return; fi
  has sudo || fail "this step needs root; run the installer as root"
  sudo "$@"
}

usage() {
  fail "use it with nothing, with 'server', or with 'server <domain>'"
}

target() {
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64 | Linux-amd64) echo x86_64-unknown-linux-musl ;;
    Linux-aarch64 | Linux-arm64) echo aarch64-unknown-linux-musl ;;
    Darwin-arm64) echo aarch64-apple-darwin ;;
    *) fail "there is no build for $(uname -s) $(uname -m); build it from https://github.com/$repository" ;;
  esac
}

packages() {
  if has apt-get; then
    root env DEBIAN_FRONTEND=noninteractive apt-get update -qq
    root env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "$@" >/dev/null
  elif has dnf; then
    root dnf install -y -q "$@"
  elif has yum; then
    root yum install -y -q "$@"
  else
    fail "install these first, then run this again: $*"
  fi
}

download() {
  curl -fsSL --retry 3 --proto '=https,http' "$1" -o "$2" || fail "cannot download $1"
}

newest() {
  if [ -n "${VERSION:-}" ]; then
    echo "$VERSION"
    return
  fi
  found=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$releases/latest") || fail "cannot reach $releases"
  case "${found##*/}" in
    v[0-9]*) echo "${found##*/}" ;;
    *) fail "$releases has no release yet" ;;
  esac
}

checked() {
  wanted=$(cut -d' ' -f1 "$2")
  if has sha256sum; then given=$(sha256sum "$1"); else given=$(shasum -a 256 "$1"); fi
  [ "${given%% *}" = "$wanted" ] || fail "the download does not match its checksum; run this again"
}

program() {
  version=$(newest)
  built="$name-$version-$(target)"
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT INT TERM
  say "Downloading $name $version..."
  download "$releases/download/$version/$built.tar.gz" "$work/program.tar.gz"
  download "$releases/download/$version/$built.tar.gz.sha256" "$work/program.sha256"
  checked "$work/program.tar.gz" "$work/program.sha256"
  tar -xzf "$work/program.tar.gz" -C "$work"
  if [ "$role" = server ] || [ "$(id -u)" = 0 ]; then
    folder=/usr/local/bin
    put="root"
  else
    folder="$HOME/.local/bin"
    put=""
  fi
  $put mkdir -p "$folder"
  for each in "$name" "$name-board"; do
    $put cp "$work/$built/$each" "$folder/.$each.new"
    $put chmod 755 "$folder/.$each.new"
    $put mv -f "$folder/.$each.new" "$folder/$each"
  done
}

personal() {
  program
  say "$name $version is in $folder."
  case ":$PATH:" in
    *":$folder:"*) ;;
    *) say "Add it to your PATH: export PATH=\"$folder:\$PATH\"" ;;
  esac
  say "Open a project folder and run: $name"
}

account() {
  person=$(id -un)
  if [ "$person" = root ]; then person="${SUDO_USER:-root}"; fi
  if [ "$person" = root ]; then
    person="$name"
    id "$person" >/dev/null 2>&1 || root useradd --create-home --shell /bin/bash "$person"
  fi
  echo "$person"
}

containers() {
  if ! has docker; then
    say "Installing Docker, which the agent's commands run in..."
    if has apt-get; then packages docker.io; else packages docker; fi
  fi
  root systemctl enable --now docker >/dev/null 2>&1 || fail "Docker did not start; see: systemctl status docker"
  root usermod -aG docker "$1"
}

service() {
  unit=$(mktemp)
  cat >"$unit" <<UNIT
[Unit]
Description=$name server
After=network-online.target docker.service
Wants=network-online.target

[Service]
User=$1
EnvironmentFile=-/etc/$name.env
ExecStart=/usr/local/bin/$name server
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
UNIT
  root install -m 644 "$unit" "/etc/systemd/system/$name.service"
  rm -f "$unit"
  root systemctl daemon-reload
  root systemctl enable "$name" >/dev/null 2>&1
  root systemctl restart "$name"
}

as() {
  person=$1
  shift
  if [ "$(id -un)" = "$person" ]; then "$@"; else root runuser -u "$person" -- env "HOME=$(getent passwd "$person" | cut -d: -f6)" "$@"; fi
}

published() {
  has apt-get || fail "a domain is set up only on Debian or Ubuntu; elsewhere put a TLS proxy in front of 127.0.0.1:4749"
  has caddy || packages caddy
  file=/etc/caddy/Caddyfile
  if [ -f "$file" ] && grep -qv '^[[:space:]]*\(#.*\)\{0,1\}$' "$file" && ! grep -q "$name server" "$file" && ! grep -q '/usr/share/caddy' "$file"; then
    fail "$file already serves something; add this to it: $domain { reverse_proxy 127.0.0.1:4749 }"
  fi
  printf '# %s server\n%s {\n    reverse_proxy 127.0.0.1:4749\n}\n' "$name" "$domain" | root tee "$file" >/dev/null
  root systemctl enable caddy >/dev/null 2>&1
  root systemctl restart caddy
}

entrance() {
  tries=0
  while [ "$tries" -lt 30 ]; do
    if link=$(as "$1" "/usr/local/bin/$name" web 2>/dev/null); then
      say "$link"
      return
    fi
    tries=$((tries + 1))
    sleep 1
  done
  fail "the server did not start; see: journalctl -u $name"
}

server() {
  [ "$(uname -s)" = Linux ] || fail "a server runs on Linux"
  [ -d /run/systemd/system ] || fail "this machine has no systemd; run '$name server' under what keeps its services up"
  case "$domain" in
    *[!a-zA-Z0-9.-]* | .* | -*) fail "$domain is not a domain" ;;
  esac
  for each in curl git tar; do has "$each" || packages "$each"; done
  person=$(account)
  program
  containers "$person"
  if [ -n "$domain" ]; then
    as "$person" "/usr/local/bin/$name" server url "https://$domain" >/dev/null
    published
  fi
  service "$person"
  say ""
  say "$name $version is running and starts with the machine."
  if [ -z "$domain" ]; then
    address=$(curl -fsS --max-time 5 https://checkip.amazonaws.com 2>/dev/null || echo "<this server>")
    say ""
    say "1. On your computer, leave this open:"
    say "   ssh -L 4749:127.0.0.1:4749 $(id -un)@$address"
    say "2. Then open the link below in your browser."
  fi
  say ""
  entrance "$person"
  say ""
  if [ "$(id -un)" = "$person" ]; then
    say "To connect your AI, run here: $name, and then /connect. For another link later: $name web"
  else
    say "To connect your AI, run here: sudo -iu $person $name, and then /connect. For another link later: sudo -iu $person $name web"
  fi
}

has curl || [ "$role" = server ] || fail "curl is missing; install it and run this again"
case "$role" in
  "") personal ;;
  server) server ;;
  *) usage ;;
esac
