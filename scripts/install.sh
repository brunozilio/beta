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
unit="/etc/systemd/system/$name.service"
proxy="/etc/caddy/Caddyfile"
door="127.0.0.1:4749"

root() {
  if [ -z "$sudo" ]; then "$@"; return; fi
  has sudo || fail "this step needs root; run the installer as root"
  sudo "$@"
}

usage() {
  fail "use it with nothing, or with install [domain], update, start, stop, status, password or uninstall"
}

talks() { (: </dev/tty) 2>/dev/null; }

ask() {
  printf '%s' "$1" >/dev/tty
  IFS= read -r answer </dev/tty || fail "nothing was typed"
}

hidden() {
  printf '%s' "$1" >/dev/tty
  trap 'stty echo </dev/tty; exit 1' INT TERM
  stty -echo </dev/tty
  IFS= read -r answer </dev/tty || { stty echo </dev/tty; fail "nothing was typed"; }
  stty echo </dev/tty
  trap - INT TERM
  printf '\n' >/dev/tty
}

proper() {
  case "$1" in
    "" | *[!a-zA-Z0-9.-]* | .* | -*) return 1 ;;
    *.*) return 0 ;;
    *) return 1 ;;
  esac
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
  if [ -n "$role" ] || [ "$(id -u)" = 0 ]; then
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
  person=$(sed -n 's/^User=//p' "$unit" 2>/dev/null || true)
  if [ -z "$person" ]; then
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
  draft=$(mktemp)
  cat >"$draft" <<UNIT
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
  root install -m 644 "$draft" "$unit"
  rm -f "$draft"
  root systemctl daemon-reload
  root systemctl enable "$name" >/dev/null 2>&1
  root systemctl restart "$name"
}

as() {
  person=$1
  shift
  if [ "$(id -un)" = "$person" ]; then "$@"; else root runuser -u "$person" -- env "HOME=$(getent passwd "$person" | cut -d: -f6)" "$@"; fi
}

taken() {
  has ss || return 1
  ss -Hltn 2>/dev/null | awk '{ print $4 }' | grep -q ':443$' || return 1
  ! systemctl is-active --quiet caddy 2>/dev/null
}

ours() {
  [ ! -f "$proxy" ] || grep -q "^# $name server$" "$proxy" || grep -q '/usr/share/caddy' "$proxy" ||
    ! grep -qv '^[[:space:]]*\(#.*\)\{0,1\}$' "$proxy"
}

published() {
  if taken || ! has apt-get || ! ours; then
    say ""
    say "Something else already answers for this machine's websites, so it was left alone."
    say "Make it send https://$domain to http://$door."
    return
  fi
  has caddy || packages caddy
  printf '# %s server\n%s {\n    reverse_proxy %s\n}\n' "$name" "$domain" "$door" | root tee "$proxy" >/dev/null
  root systemctl enable caddy >/dev/null 2>&1
  root systemctl restart caddy
}

up() {
  tries=0
  while [ "$tries" -lt 30 ]; do
    if curl -fs -o /dev/null --max-time 2 "http://$door/"; then return; fi
    tries=$((tries + 1))
    sleep 1
  done
  fail "the server did not start; see: journalctl -u $name"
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

choose_password() {
  while :; do
    hidden "Password for $admin, 10 characters or more: "
    password="$answer"
    if [ "${#password}" -lt 10 ]; then
      say "That is too short."
      continue
    fi
    hidden "Type it again: "
    if [ "$answer" = "$password" ]; then return; fi
    say "The two are not the same."
  done
}

choose_admin() {
  while :; do
    ask "Username of the administrator [admin]: "
    admin="${answer:-admin}"
    case "$admin" in
      owner | *[!a-zA-Z0-9._@-]*) say "Use letters, digits, dots, hyphens, underscores or @, and not owner." ;;
      *) break ;;
    esac
  done
  choose_password
}

choose() {
  say "Setting up the $name server. Nothing changes until you have answered."
  say ""
  say "1 of 2  Address"
  while [ -z "$domain" ]; do
    ask "Domain that points to this machine, such as agents.company.com (Enter for none): "
    if [ -z "$answer" ]; then break; fi
    if proper "$answer"; then domain="$answer"; else say "$answer is not a domain."; fi
  done
  say ""
  say "2 of 2  Administrator"
  choose_admin
  say ""
}

keep_password() {
  printf '%s\n' "$password" | as "$1" "/usr/local/bin/$name" access password "$admin" admin >/dev/null
}

linux() {
  [ "$(uname -s)" = Linux ] || fail "a server runs on Linux"
  [ -d /run/systemd/system ] || fail "this machine has no systemd; run '$name server' under what keeps its services up"
}

installed() {
  linux
  [ -f "$unit" ] || fail "there is no $name server on this machine; run: $name cloud install"
}

told() {
  say ""
  say "$name $version is running and starts with the machine."
  say ""
  if [ -n "$domain" ]; then
    say "Open:     https://$domain"
  else
    address=$(curl -fsS --max-time 5 https://checkip.amazonaws.com 2>/dev/null || echo "<this server>")
    say "Without a domain the server is reached through SSH. On your computer, leave this open:"
    say "  ssh -L 4749:$door $(id -un)@$address"
    say "Open:     http://$door"
  fi
  if [ -n "$admin" ]; then
    say "Sign in:  $admin, with the password you chose"
  else
    entrance "$1"
  fi
  say ""
  say "Connect your AI:  sudo -iu $1 $name, and then /connect"
  say "Connect GitHub:   sudo -iu $1 gh auth login"
  say "Later: $name cloud update, start, stop, status, password or uninstall."
}

install_server() {
  linux
  [ -z "$domain" ] || proper "$domain" || fail "$domain is not a domain"
  admin=""
  if [ -f "$unit" ] && [ -z "$domain" ]; then
    update_server
    return
  fi
  if [ ! -f "$unit" ] && talks; then choose; fi
  for each in curl git tar; do has "$each" || packages "$each"; done
  has gh || (packages gh) >/dev/null 2>&1 || say "The GitHub CLI (gh) was not found; install it for the board to open pull requests."
  person=$(account)
  program
  containers "$person"
  if [ -n "$domain" ]; then
    as "$person" "/usr/local/bin/$name" server url "https://$domain" >/dev/null
    published
  fi
  if [ -n "$admin" ]; then keep_password "$person"; fi
  service "$person"
  up
  told "$person"
}

update_server() {
  installed
  program
  root systemctl restart "$name"
  up
  say "$name $version is running."
}

change_password() {
  installed
  talks || fail "run this in a terminal"
  person=$(account)
  choose_admin
  keep_password "$person"
  say "$admin signs in with the new password."
}

show_status() {
  installed
  state=$(systemctl is-active "$name" || true)
  say "$name is $state."
  say "Logs: journalctl -u $name"
}

uninstall_server() {
  installed
  talks || fail "run this in a terminal"
  person=$(account)
  ask "This removes the server and keeps its data. Type $name to go on: "
  [ "$answer" = "$name" ] || fail "nothing was removed"
  root systemctl disable --now "$name" >/dev/null 2>&1 || true
  root rm -f "$unit" "/usr/local/bin/$name" "/usr/local/bin/$name-board"
  root systemctl daemon-reload
  if [ -f "$proxy" ] && grep -q "^# $name server$" "$proxy"; then
    root systemctl disable --now caddy >/dev/null 2>&1 || true
    root rm -f "$proxy"
  fi
  say "The server is gone. Its data is still in $(getent passwd "$person" | cut -d: -f6)/.$name."
}

elsewhere() {
  talks || fail "run this in a terminal"
  kept="$HOME/.$name/cloud"
  target="" identity=""
  if [ -f "$kept" ]; then
    target=$(sed -n 1p "$kept")
    identity=$(sed -n 2p "$kept")
  fi
  if [ "$role" = install ] || [ -z "$target" ]; then
    say "The server goes on a Linux machine reached over SSH."
    while :; do
      ask "Where, as user@address${target:+ [$target]}: "
      answer="${answer:-$target}"
      case "$answer" in
        "" | -* | *[!a-zA-Z0-9.@:_-]*) say "Write it as ubuntu@203.0.113.7." ;;
        *) break ;;
      esac
    done
    target="$answer"
    ask "SSH key file (Enter for ${identity:-your usual one}): "
    identity="${answer:-$identity}"
    case "$identity" in "~/"*) identity="$HOME/${identity#"~/"}" ;; esac
    [ -z "$identity" ] || [ -f "$identity" ] || fail "there is no file $identity"
    mkdir -p "$HOME/.$name"
    printf '%s\n%s\n' "$target" "$identity" >"$kept"
  fi
  set -- -t
  if [ -n "$identity" ]; then set -- "$@" -i "$identity"; fi
  exec ssh "$@" "$target" "curl -fsSL $releases/latest/download/install.sh | sh -s -- $role" </dev/tty
}

remote() { [ "$(uname -s)" = Darwin ]; }

if [ -n "$role" ] && remote; then
  if [ "$role" = server ]; then role=install; fi
  elsewhere
fi
has curl || [ -n "$role" ] || fail "curl is missing; install it and run this again"
case "$role" in
  "") personal ;;
  server | install) install_server ;;
  update) update_server ;;
  start)
    installed
    root systemctl start "$name"
    up
    say "$name is running."
    ;;
  stop)
    installed
    root systemctl stop "$name"
    say "$name stopped; it starts again with the machine or with: $name cloud start"
    ;;
  status) show_status ;;
  password) change_password ;;
  uninstall) uninstall_server ;;
  *) usage ;;
esac
