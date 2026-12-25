#!/bin/sh
set -eu

name="@name@"
repository="@repository@"
own="@version@"
releases="${INSTALL_FROM:-https://github.com/$repository/releases}"
role="${1:-}"
domain="${2:-}"
now=""
if [ "$domain" = --now ]; then now=yes domain=""; fi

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
guard="$name-metadata-block.service"
guarded="/etc/systemd/system/$guard"
mark="/run/$name-metadata-block"
network="$name-sandbox"
bridge="sb-$(printf '%.12s' "$name")"
asker="$name-update.path"
updater="$name-update.service"
desk="/var/lib/$name-update"
holding=""
metadata="169.254.169.254 169.254.170.2 169.254.170.23 169.254.0.23 169.254.42.42 100.100.100.200"
metadata6="fd00:ec2::254 fd00:ec2::23 fd20:ce::254"

root() {
  if [ -z "$sudo" ]; then "$@"; return; fi
  has sudo || fail "this step needs root; run the installer as root"
  sudo "$@"
}

usage() {
  fail "use it with nothing, or with install [domain], update [--now], start, stop, status, password or uninstall"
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
    *) fail "there is no build for $(uname -s) $(uname -m); build it from https://github.com/$repository" ;;
  esac
}

packages() {
  if has apt-get; then
    root env DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=300 update -qq
    root env DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=300 install -y -qq "$@" >/dev/null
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

ended() {
  code=$?
  trap - EXIT
  if [ -n "${work:-}" ]; then rm -rf "$work"; fi
  if [ -n "$holding" ]; then
    if [ "$code" = 0 ]; then tells over; else tells failed; fi >/dev/null || true
  fi
  exit "$code"
}

fetched() {
  built="$name-$version-$(target)"
  [ -z "${work:-}" ] || rm -rf "$work"
  work=$(mktemp -d)
  trap ended EXIT
  trap 'exit 130' HUP INT TERM
  say "Downloading $name $version..."
  download "$releases/download/$version/$built.tar.gz" "$work/program.tar.gz"
  download "$releases/download/$version/$built.tar.gz.sha256" "$work/program.sha256"
  checked "$work/program.tar.gz" "$work/program.sha256"
  tar -xzf "$work/program.tar.gz" -C "$work" || fail "cannot unpack $built"
}

placed() {
  if [ -z "$role" ] && [ -n "${INSTALL_INTO:-}" ]; then
    folder="$INSTALL_INTO"
    put=""
  elif [ -n "$role" ] || [ "$(id -u)" = 0 ]; then
    folder=/usr/local/bin
    put="root"
  else
    folder="$HOME/.local/bin"
    put=""
  fi
  $put mkdir -p "$folder"
  $put cp "$work/$built/$name" "$folder/.$name.new"
  $put chmod 755 "$folder/.$name.new"
  $put mv -f "$folder/.$name.new" "$folder/$name"
  $put rm -f "$folder/$name-board"
}

program() {
  version=$(newest)
  fetched
  placed
}

refresh() {
  if [ -f "$unit" ] && grep -q "^ExecStart=$INSTALL_INTO/$name " "$unit"; then
    fail "the server on this machine runs this program; update both with: $name cloud update"
  fi
  version=$(newest)
  if [ "$version" = "${INSTALL_HAS:-}" ]; then
    say "$name $version is already the latest."
    return
  fi
  [ -w "$INSTALL_INTO" ] || fail "you cannot write in $INSTALL_INTO; run: sudo $INSTALL_INTO/$name update"
  VERSION="$version"
  program
  say "$name $version is in $folder. Sessions already open keep the version they started with."
}

personal() {
  if [ -n "${INSTALL_INTO:-}" ]; then
    refresh
    return
  fi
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

guarding() {
  cat <<'UNIT' | sed -e "s|@tool@|$name|g" -e "s|@four@|$metadata|g" -e "s|@six@|$metadata6|g" -e "s|@bridge@|$bridge|g" -e "s|@mark@|$mark|g"
[Unit]
Description=Keep the containers of @tool@ away from the cloud's metadata service and this machine
After=docker.service
PartOf=docker.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/bin/sh -c 'umask 022; for on in docker0 @bridge@; do for to in @four@; do for kind in tcp udp; do set -- DOCKER-USER -i $$on -d $$to -p $$kind ! --dport 53 -j REJECT; iptables -w -C "$$@" 2>/dev/null || iptables -w -I "$$@" || { rm -f @mark@; iptables -w -C DOCKER-USER -i docker0 -d 169.254.169.254 -p tcp ! --dport 53 -j REJECT 2>/dev/null || echo none >@mark@; exit 1; }; done; done; done; while iptables -w -D DOCKER-USER -i docker0 -d 169.254.169.254 -j REJECT 2>/dev/null; do :; done; echo @bridge@ >@mark@'
ExecStart=-/bin/sh -c 'for on in docker0 @bridge@; do for to in @six@; do for kind in tcp udp; do set -- DOCKER-USER -i $$on -d $$to -p $$kind ! --dport 53 -j REJECT; ip6tables -w -C "$$@" 2>/dev/null || ip6tables -w -I "$$@" || exit 1; done; done; done'
ExecStart=-/bin/sh -c 'set -- INPUT -i @bridge@ -p tcp -m conntrack --ctstate NEW -m multiport ! --dports 53,80,443 -j REJECT; iptables -w -C "$$@" 2>/dev/null || iptables -w -I "$$@"; set -- INPUT -i @bridge@ -p udp ! --dport 53 -m conntrack --ctstate NEW -j REJECT; iptables -w -C "$$@" 2>/dev/null || iptables -w -I "$$@"'

[Install]
WantedBy=docker.service
UNIT
}

guard_holds() {
  systemctl is-active --quiet "$guard" || return 1
  [ "$(cat "$mark" 2>/dev/null)" = "$bridge" ] || return 1
  [ "$(id -u)" = 0 ] || sudo -n true 2>/dev/null || return 0
  for each in docker0 "$bridge"; do
    root iptables -w -C DOCKER-USER -i "$each" -d 169.254.169.254 -p tcp ! --dport 53 -j REJECT 2>/dev/null || return 1
  done
}

guards() {
  draft=$(mktemp) || return 1
  guarding >"$draft"
  if cmp -s "$draft" "$guarded" && guard_holds; then
    rm -f "$draft"
    return
  fi
  root install -m 644 "$draft" "$guarded" && root systemctl daemon-reload &&
    root systemctl enable "$guard" && root systemctl restart "$guard"
  code=$?
  rm -f "$draft"
  return "$code"
}

unguarded() {
  root systemctl disable --now "$guard"
  root rm -f "$guarded" "$mark"
  for kind in tcp udp; do
    for on in docker0 "$bridge"; do
      for to in $metadata; do root iptables -w -D DOCKER-USER -i "$on" -d "$to" -p "$kind" ! --dport 53 -j REJECT; done
      for to in $metadata6; do root ip6tables -w -D DOCKER-USER -i "$on" -d "$to" -p "$kind" ! --dport 53 -j REJECT; done
    done
  done
  root iptables -w -D INPUT -i "$bridge" -p tcp -m conntrack --ctstate NEW -m multiport ! --dports 53,80,443 -j REJECT
  root iptables -w -D INPUT -i "$bridge" -p udp ! --dport 53 -m conntrack --ctstate NEW -j REJECT
  root docker network rm "$network"
}

asking() {
  cat <<UNIT
[Unit]
Description=Update the $name server when its page asks

[Path]
PathChanged=$desk/ask

[Install]
WantedBy=multi-user.target
UNIT
}

updating() {
  cat <<UNIT
[Unit]
Description=Update the $name server to its latest release

[Service]
Type=oneshot
Environment=HOME=/root
ExecStart=/usr/local/bin/$name cloud update
UNIT
}

placed_unit() {
  draft=$(mktemp) || return 1
  "$1" >"$draft"
  code=0
  if ! cmp -s "$draft" "/etc/systemd/system/$2"; then
    fresh=yes
    root install -m 644 "$draft" "/etc/systemd/system/$2" || code=1
  fi
  rm -f "$draft"
  return "$code"
}

askable() {
  root install -d -m 755 "$desk" || return 1
  fresh=""
  if [ -z "$(find "$desk/ask" -user "$1" 2>/dev/null)" ]; then
    fresh=yes
    root systemctl stop "$asker" 2>/dev/null || true
    root install -m 600 /dev/null "$desk/ask" && root chown "$1" "$desk/ask" || return 1
  fi
  placed_unit updating "$updater" && placed_unit asking "$asker" || return 1
  if [ -z "$fresh" ] && systemctl is-active --quiet "$asker"; then return; fi
  root systemctl daemon-reload && root systemctl enable "$asker" && root systemctl restart "$asker"
}

unasked() {
  root systemctl disable --now "$asker"
  root rm -f "/etc/systemd/system/$asker" "/etc/systemd/system/$updater"
  root rm -rf "$desk"
}

kept_away() {
  if has docker; then (guards) >/dev/null 2>&1 || true; fi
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

is_me() {
  [ "$1" = "$(id -u)" ] || [ "$(id -u "$1" 2>/dev/null)" = "$(id -u)" ]
}

as() {
  person=$1
  shift
  if is_me "$person"; then "$@"; else root runuser -u "$person" -- env "HOME=$(getent passwd "$person" | cut -d: -f6)" "$@"; fi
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

answers() {
  tries=0
  while [ "$tries" -lt "$1" ]; do
    if curl -fs -o /dev/null --max-time 2 "http://$door/" &&
      curl -fs -o /dev/null --max-time 5 "http://$door/api/me"; then return; fi
    tries=$((tries + 1))
    sleep 1
  done
  return 1
}

up() {
  answers 30 || fail "the server did not start; see: journalctl -u $name"
}

works() {
  answers 60 || return 1
  found=$(as "$person" "/usr/local/bin/$name" daemon check </dev/null 2>/dev/null) || return 0
  case "$found" in wrong:*) return 1 ;; esac
}

kept="/usr/local/bin/.$name.old"
trying="/usr/local/bin/.$name.trying"

undone() {
  why="$name $version does not work on this server"
  [ -f "$kept" ] || fail "$why and there is no earlier program to go back to; see: journalctl -u $name"
  root mv -f "$kept" "/usr/local/bin/$name"
  root rm -f "$trying"
  { root systemctl restart "$name" && answers 60; } || fail "$why, and neither does the earlier one, which is back; see: journalctl -u $name"
  fail "$why, so the earlier program is back and running; see: journalctl -u $name"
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
    say "  ssh -L 4749:$door $(id -un 2>/dev/null || echo "<user>")@$address"
    say "Open:     http://$door"
  fi
  if [ -n "$admin" ]; then
    say "Sign in:  $admin, with the password you chose"
  else
    entrance "$1"
  fi
  say ""
  say "Connect your AI:  on that page, in Accounts"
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
  kept_away
  if [ -n "$domain" ]; then
    as "$person" "/usr/local/bin/$name" server url "https://$domain" >/dev/null
    published
  fi
  if [ -n "$admin" ]; then keep_password "$person"; fi
  service "$person"
  (askable "$person") >/dev/null 2>&1 || true
  up
  told "$person"
}

wanted() {
  asked=$(newest) || return 1
  if [ -n "${VERSION:-}" ] && [ -n "${UPDATE_NEWER:-}" ] && found=$(VERSION="" newest 2>/dev/null); then
    printf '%s\n%s\n' "$asked" "$found" | sort -V | tail -n 1
  else
    echo "$asked"
  fi
}

ahead() {
  [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$1" ]
}

handed() {
  if [ "${UPDATE_HANDED:-}" = "$version" ] || ! ahead "$version" "$own"; then return; fi
  from="$releases/download/$version/install.sh"
  rules=$(curl -fsSL --retry 3 --proto '=https,http' "$from") || fail "cannot download $from"
  if [ -z "${VERSION:-}" ]; then export UPDATE_NEWER=yes; fi
  export VERSION="$version" UPDATE_HANDED="$version"
  code=0
  printf '%s\n' "$rules" | sh -s -- update ${now:+--now} || code=$?
  exit "$code"
}

renewed() {
  later=$(wanted 2>/dev/null) || return 1
  [ "$later" != "$version" ] || return 1
  version="$later"
  left=$((limit - spent))
  if [ "$left" -lt 0 ]; then left=0; fi
  export UPDATE_WAIT="$left"
  handed
  fetched
}

tells() { as "$person" "/usr/local/bin/$name" daemon update "$1" </dev/null 2>/dev/null; }

busy() {
  count=$(tells waiting) ||
    count=$(as "$person" "/usr/local/bin/$name" daemon busy </dev/null 2>/dev/null) || return 1
  case "$count" in
    cancelled) fail "$cancelled" ;;
    unknown) tasks="an unknown number of tasks" ;;
    "" | 0 | *[!0-9]*) return 1 ;;
    1) tasks="1 task" ;;
    *) tasks="$count tasks" ;;
  esac
}

quiet() {
  while busy; do
    if [ "$spent" -ge "$limit" ]; then
      say "Updating with $tasks still under way."
      return 1
    fi
    if [ "$spent" = 0 ]; then
      say "Waiting up to $((limit / 60)) minutes for $tasks under way; to go at once: $name cloud update --now"
    fi
    sleep "$pause"
    spent=$((spent + pause))
  done
}

settled() {
  spent=0
  limit=${UPDATE_WAIT:-1800}
  pause=${UPDATE_PAUSE:-15}
  if [ -n "$now" ]; then limit=0; fi
  while quiet; do
    if [ "$spent" = 0 ] || ! renewed; then return; fi
  done
  if [ "$spent" != 0 ]; then renewed || true; fi
}

current() {
  [ ! -e "$trying" ] && cmp -s "$work/$built/$name" "/usr/local/bin/$name" && systemctl is-active --quiet "$name"
}

replaced() {
  exec 9<"$unit"
  if has flock; then flock 9; fi
  if current; then return; fi
  trap '' HUP INT TERM
  if [ "$(tells installing)" = cancelled ]; then fail "$cancelled"; fi
  if [ -f "/usr/local/bin/$name" ] && { [ ! -e "$trying" ] || [ ! -f "$kept" ]; }; then
    root cp -p "/usr/local/bin/$name" "$kept.new"
    root mv -f "$kept.new" "$kept"
  fi
  root touch "$trying"
  placed
  { root systemctl restart "$name" && works; } || undone
  root rm -f "$trying"
}

strays() (
  every="$PATH:${HOME:-}/.local/bin"
  seen=:
  IFS=:
  set -f
  for each in $every; do
    copy="$each/$name"
    case "$seen" in *":$copy:"*) continue ;; esac
    seen="$seen$copy:"
    if [ -f "$copy" ] && [ -x "$copy" ] && ! [ "$copy" -ef "/usr/local/bin/$name" ] &&
      ! cmp -s "$copy" "/usr/local/bin/$name"; then
      say "Another version of $name is at $copy; refresh it with: $copy update"
    fi
  done
)

update_server() {
  installed
  person=$(account)
  holding=yes
  cancelled="an administrator cancelled this update on the page"
  trap ended EXIT
  trap 'exit 130' HUP INT TERM
  version=$(wanted)
  handed
  fetched
  kept_away
  (askable "$person") >/dev/null 2>&1 || true
  if ! current; then
    settled
    replaced
  fi
  say "$name $version is running."
  strays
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
  if has docker && ! guard_holds; then
    say "The agent's commands may reach this machine's cloud metadata service and the containers of other sessions; run: $name cloud update, and then see: systemctl status $guard"
  fi
  say "Logs: journalctl -u $name"
}

uninstall_server() {
  installed
  talks || fail "run this in a terminal"
  person=$(account)
  ask "This removes the server and keeps its data. Type $name to go on: "
  [ "$answer" = "$name" ] || fail "nothing was removed"
  root systemctl disable --now "$name" >/dev/null 2>&1 || true
  (set +e; unasked) >/dev/null 2>&1 || true
  if has docker; then (set +e; unguarded) >/dev/null 2>&1 || true; fi
  root rm -f "$unit" "/usr/local/bin/$name" "/usr/local/bin/$name-board" "$kept" "$trying"
  root systemctl daemon-reload
  if [ -f "$proxy" ] && grep -q "^# $name server$" "$proxy"; then
    root systemctl disable --now caddy >/dev/null 2>&1 || true
    root rm -f "$proxy"
  fi
  say "The server is gone. Its data is still in $(getent passwd "$person" | cut -d: -f6)/.$name."
}

quoted() { printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"; }

kept() { sed -n "s/^$1=//p" "$record" 2>/dev/null || true; }

recall() {
  record="$HOME/.$name/cloud"
  target=$(kept target)
  identity=$(kept identity)
  known=$(kept known)
  payer=$(kept account)
  region=$(kept region)
  machine=$(kept machine)
}

keep() {
  (
    umask 077
    mkdir -p "$HOME/.$name"
    for each in target identity known account region machine; do
      case "$each" in
        target) value="$target" ;;
        identity) value="$identity" ;;
        known) value="$known" ;;
        account) value="$payer" ;;
        region) value="$region" ;;
        machine) value="$machine" ;;
      esac
      if [ -n "$value" ]; then printf '%s=%s\n' "$each" "$value"; fi
    done >"$record.new"
    mv -f "$record.new" "$record"
  )
}

reach() {
  order="$1"
  shift
  if [ -n "$identity" ]; then set -- "$@" -i "$identity" -o IdentitiesOnly=yes; fi
  if [ -n "$known" ]; then
    set -- "$@" -o "UserKnownHostsFile=\"$known\"" -o StrictHostKeyChecking=accept-new
  fi
  ssh "$@" -o ConnectTimeout=20 "$target" "$order"
}

there() {
  from="$releases/latest/download"
  case "$1" in
    update*) ;;
    *) if [ -n "${VERSION:-}" ]; then from="$releases/download/$VERSION"; fi ;;
  esac
  given=""
  if [ -n "${INSTALL_FROM:-}" ]; then given="INSTALL_FROM=$(quoted "$INSTALL_FROM"); export INSTALL_FROM; "; fi
  if [ -n "${VERSION:-}" ]; then given="${given}VERSION=$(quoted "$VERSION"); export VERSION; "; fi
  if [ -n "${UPDATE_WAIT:-}" ]; then given="${given}UPDATE_WAIT=$(quoted "$UPDATE_WAIT"); export UPDATE_WAIT; "; fi
  order="${given}script=\$(curl -fsSL $(quoted "$from/install.sh")) && printf \"%s\\n\" \"\$script\" | sh -s -- $1"
  reach "sh -c $(quoted "$order")" -t </dev/tty
}

from_here() {
  line="ssh"
  if [ -n "$identity" ]; then line="ssh -i $(quoted "$identity")"; fi
  say ""
  say "From this computer:"
  say "  a shell on the server:          $line $target"
  say "  the page, if it has no domain:  $line -L 4749:$door $target"
}

choose_server() {
  while :; do
    ask "Where, as user@address${target:+ [$target]}: "
    answer="${answer:-$target}"
    case "$answer" in
      "" | -* | *[!a-zA-Z0-9.@:_-]*) say "Write it as ubuntu@203.0.113.7." ;;
      *) break ;;
    esac
  done
  if [ "$answer" != "$target" ]; then identity="" known=""; fi
  target="$answer"
  while :; do
    ask "SSH key file (Enter for ${identity:-your usual one}): "
    if [ -z "$answer" ]; then break; fi
    answer=$(printf '%s' "$answer" | sed -e 's/ *$//' -e "s/^'\(.*\)'$/\1/" -e 's/^"\(.*\)"$/\1/' -e 's/\\\(.\)/\1/g')
    case "$answer" in "~/"*) answer="$HOME/${answer#"~/"}" ;; esac
    case "$answer" in /*) ;; *) answer="$PWD/$answer" ;; esac
    if [ -f "$answer" ]; then
      identity="$answer"
      break
    fi
    say "There is no file $answer."
  done
  keep
}

cloud() { AWS_PAGER="" aws --region "$region" lightsail "$@"; }

signed_in() {
  has aws || fail "creating a machine needs the AWS CLI; run: brew install awscli, then: aws login"
  AWS_PAGER="" aws sts get-caller-identity --query Account --output text 2>/dev/null ||
    fail "the AWS CLI is not signed in; run: aws login (or aws configure), then this again"
}

choose_region() {
  region=$(aws configure get region 2>/dev/null || true)
  region="${region:-us-east-1}"
  regions=$(cloud get-regions --query 'regions[].[name,displayName]' --output text 2>/dev/null) || {
    region=us-east-1
    regions=$(cloud get-regions --query 'regions[].[name,displayName]' --output text) || fail "AWS did not list its regions"
  }
  listed() { printf '%s\n' "$regions" | awk -v wanted="$1" '$1 == wanted { found = 1 } END { exit !found }'; }
  listed "$region" || region=us-east-1
  printf '%s\n' "$regions" | awk -F '\t' '{ printf "  %-16s %s\n", $1, $2 }'
  while :; do
    ask "Region [$region]: "
    if listed "${answer:-$region}"; then break; fi
    say "$answer is not in the list."
  done
  region="${answer:-$region}"
  say ""
}

choose_size() {
  sizes=$(cloud get-bundles --query 'bundles[?isActive && publicIpv4AddressCount==`1` && contains(supportedPlatforms, `LINUX_UNIX`)].[bundleId,price,ramSizeInGb,cpuCount,diskSizeInGb]' --output text) ||
    fail "AWS did not list its sizes"
  sizes=$(printf '%s\n' "$sizes" | awk '$1 !~ /^[mc]_/ && $3 >= 1 && $3 <= 16' | sort -k 2,2n)
  [ -n "$sizes" ] || fail "AWS offers no size for a server in $region; choose another region"
  printf '%s\n' "$sizes" | awk '{ printf "  %d  %g GB of memory, %d CPUs, %d GB of disk, US$ %g a month\n", NR, $3, $4, $5, $2 }'
  usual=$(printf '%s\n' "$sizes" | awk '$3 >= 2 { print NR; exit }')
  usual="${usual:-1}"
  while :; do
    ask "Size [$usual]: "
    answer="${answer:-$usual}"
    size=$(printf '%s\n' "$sizes" | awk -v wanted="$answer" 'NR "" == wanted ""')
    if [ -n "$size" ]; then break; fi
    say "Type one of the numbers above."
  done
  zone=$(cloud get-regions --include-availability-zones --query "regions[?name=='$region'].availabilityZones[0].zoneName" --output text) || zone=""
  case "$zone" in "$region"*) ;; *) fail "AWS did not say where in $region to create it" ;; esac
  bundle=$(printf '%s\n' "$size" | awk '{ print $1 }')
  price=$(printf '%s\n' "$size" | awk '{ printf "%g", $2 }')
  say ""
}

unfinished() {
  trap - INT TERM
  say ""
  say "The machine was not finished while $doing."
  if [ -n "$made" ]; then
    say "Already in your AWS account, in $region:$made."
  fi
  say "That last step may have left something too. To remove all of it: $name cloud uninstall"
  exit 1
}

made() { made="$made${made:+,} $1"; }

waited() {
  tries=0
  until "$@"; do
    tries=$((tries + 1))
    [ "$tries" -lt 60 ] || return 1
    sleep "${PAUSE:-5}"
  done
}

running() { [ "$(cloud get-instance-state --instance-name "$machine" --query state.name --output text 2>/dev/null)" = running ]; }

answering() { reach "cloud-init status --wait >/dev/null 2>&1 || true" -o BatchMode=yes -o ConnectTimeout=5 </dev/null 2>/dev/null; }

build_machine() {
  made=""
  trap unfinished INT TERM
  doing="creating the SSH key"
  say "Creating the machine. This takes a minute or two."
  (
    umask 077
    cloud create-key-pair --key-pair-name "$machine-key" --query privateKeyBase64 --output text >"$identity"
  ) || unfinished
  made "the key pair $machine-key"
  doing="creating the instance"
  cloud create-instances --instance-names "$machine" --availability-zone "$zone" --blueprint-id ubuntu_24_04 \
    --bundle-id "$bundle" --key-pair-name "$machine-key" >/dev/null || unfinished
  made "the instance $machine"
  doing="waiting for the instance to start"
  waited running || unfinished
  doing="reserving the address"
  cloud allocate-static-ip --static-ip-name "$machine-ip" >/dev/null || unfinished
  made "the static IP $machine-ip"
  cloud attach-static-ip --static-ip-name "$machine-ip" --instance-name "$machine" >/dev/null || unfinished
  address=$(cloud get-static-ip --static-ip-name "$machine-ip" --query staticIp.ipAddress --output text) || unfinished
  case "$address" in "" | *[!0-9.]*) unfinished ;; esac
  target="ubuntu@$address"
  keep
  doing="opening the ports"
  cloud put-instance-public-ports --instance-name "$machine" --port-infos fromPort=22,toPort=22,protocol=tcp \
    fromPort=80,toPort=80,protocol=tcp fromPort=443,toPort=443,protocol=tcp >/dev/null || unfinished
  doing="waiting for the machine to answer"
  waited answering || unfinished
  trap - INT TERM
  say ""
  say "The machine is ready at $address."
  say "To use a domain, point it at $address now (an A record), and give it below."
  say ""
}

create_machine() {
  if [ -n "$machine" ]; then
    fail "the machine $machine, created before, is still yours; remove it first with: $name cloud uninstall"
  fi
  payer=$(signed_in)
  choose_region
  choose_size
  machine="$name-$(date -u +%Y%m%d-%H%M%S)"
  say "AWS account $payer, $region: one Ubuntu server named $machine, with a fixed address"
  say "and ports 22, 80 and 443 open. AWS charges about US\$ $price a month, plus taxes, until you remove it."
  ask "Create it? [y/N] "
  case "$answer" in y | Y | yes | YES | Yes) ;; *) fail "nothing was created" ;; esac
  target=""
  identity="$HOME/.$name/$machine.pem"
  known="$HOME/.$name/$machine.known"
  keep
  build_machine
}

choose_place() {
  say "Where should the $name server run?"
  say "  1  On a Linux server I already have, reached over SSH"
  say "  2  On a new machine on AWS (Lightsail), created now and paid to AWS"
  usual=1
  if [ -n "$machine" ] && [ -n "$target" ]; then
    say "  3  On $machine, created before ($target)"
    usual=3
  fi
  while :; do
    ask "Choose [$usual]: "
    case "${answer:-$usual}" in
      1)
        if [ -n "$machine" ]; then
          fail "the machine $machine, created before, is still yours; remove it first with: $name cloud uninstall"
        fi
        choose_server
        return
        ;;
      2)
        create_machine
        return
        ;;
      3) if [ "$usual" = 3 ]; then return; fi ;;
    esac
    say "Type one of the numbers above."
  done
}

dropped() {
  thing="$1"
  shift
  if said=$(cloud "$@" 2>&1); then
    say "Deleted the $thing $machine."
    return
  fi
  case "$said" in
    *NotFoundException* | *DoesNotExist*) return ;;
  esac
  say "The $thing $machine was not deleted: $said"
  remains=1
}

gone() {
  found=$(cloud get-instance --instance-name "$machine" 2>&1) && return 1
  case "$found" in *NotFoundException* | *DoesNotExist*) return 0 ;; *) return 1 ;; esac
}

delete_machine() {
  say ""
  say "The machine $machine was created on AWS ($region) and is charged until it is deleted."
  ask "To delete it with its disk, address and key, and everything on it, type $machine (Enter keeps it): "
  if [ "$answer" != "$machine" ]; then
    say "The machine was kept, and AWS goes on charging for it."
    return
  fi
  now=$(signed_in)
  [ "$now" = "$payer" ] || fail "the AWS CLI is signed in to account $now, and the machine is in $payer; sign in there and run this again"
  remains=""
  dropped instance delete-instance --instance-name "$machine"
  if [ -z "$remains" ]; then waited gone || remains=1; fi
  dropped "static IP" release-static-ip --static-ip-name "$machine-ip"
  dropped "key pair" delete-key-pair --key-pair-name "$machine-key"
  [ -z "$remains" ] || fail "something is left in $region; run this again to finish"
  rm -f "$HOME/.$name/$machine.pem" "$HOME/.$name/$machine.known" "$record"
  say "Nothing of it is left on AWS."
}

uninstall_there() {
  code=0
  if [ -n "$target" ]; then there uninstall || code=$?; fi
  if [ -z "$machine" ]; then exit "$code"; fi
  case "$code" in
    0) ;;
    255) say "The machine did not answer." ;;
    *) say "The server was not removed." ;;
  esac
  delete_machine
}

elsewhere() {
  talks || fail "run this in a terminal"
  recall
  if [ "$role" = install ]; then
    choose_place
  elif [ -z "$target" ] && [ -z "$machine" ]; then
    say "The server is on a Linux machine reached over SSH."
    choose_server
  fi
  if [ "$role" = uninstall ]; then
    uninstall_there
    exit
  fi
  [ -n "$target" ] || fail "the machine $machine was not finished; remove it with: $name cloud uninstall"
  there "$role${now:+ --now}"
  if [ "$role" = install ]; then from_here; fi
  exit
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
