pub const STATE: &str = "/.sync";
pub const STALE: i32 = 97;
pub const LARGE: i32 = 96;

const LISTS: &str = r##"set -f
S=/.sync
export LC_ALL=C GIT_OPTIONAL_LOCKS=0
umask 022
each() { xargs -0 -r stat -c "%f %s %.9Y %.9Z|$1%n" -- 2>/dev/null; }
inside() { printf '%s' "$1" | sed 's/%/%%/g'; }
drafted() {
  [ -n "$PROTOTYPE" ] && [ -d "$PROTOTYPE" ] && [ ! -h "$PROTOTYPE" ] || return 0
  t=$(printf '%s\n' "$TREES" | head -n 1)
  g=$(cd "$t" && git -c safe.directory='*' rev-parse --absolute-git-dir) || return 0
  ( cd "$PROTOTYPE" && git -c core.fsmonitor=false -c safe.directory='*' --git-dir "$g" --work-tree . ls-files -z -co --exclude-standard | each "$(inside "$PROTOTYPE")/" )
  printf '%s\n' "$TREES" | while IFS= read -r t; do
    p="$PROTOTYPE/${t##*/}"
    [ -n "$t" ] && [ -d "$p" ] && [ ! -h "$p" ] || continue
    ( cd "$t" && git -c core.fsmonitor=false -c safe.directory='*' ls-files -z -c ) | ( cd "$p" && each "$(inside "$p")/" )
  done
}
list() {
  printf '%s\n' "$TREES" | while IFS= read -r t; do
    [ -n "$t" ] || continue
    ( cd "$t" && git -c core.fsmonitor=false -c safe.directory='*' ls-files -z -co --exclude-standard | each "$(inside "$t")/" )
  done
  if [ -n "$LOOSE" ]; then
    find "$LOOSE" -mindepth 1 -type d '(' -path "$PROTOTYPE" -o -exec test -e '{}/.git' ';' ')' -prune -o '(' -type f -o -type l ')' -print0 | each ''
    drafted
  fi
  printf '%s\n' "$GITS" | while IFS= read -r g; do
    [ -e "$g" ] || continue
    find "$g" -type f ! -name '*.lock' ! -name config.worktree ! -name commondir ! -name gitdir -print0 | each ''
  done
}
listed() { list | grep -E '^[0-9a-f]+ [0-9]+ [0-9.]+ [0-9.]+\|/' | sort -u; }
names() { cut -d'|' -f2- | sort -u; }
[ "$COMMIT" != 1 ] || [ ! -e "$S/next" ] || mv -f "$S/next" "$S/seen"
"##;

const LAYS: &str = r##"if [ "$FRESH" = 1 ]; then
  set +f
  printf '%s\n' "$FOLDERS" | while IFS= read -r f; do find "$f" -mindepth 1 '(' ! -path "$PROTOTYPE" -o ! -type d ')' -delete 2>/dev/null; done
  rm -f "$S"/*
  : > "$S/seen"
else
  [ "$(cat "$S/generation" 2>/dev/null)" = "$GENERATION" ] || exit 97
fi
listed | comm -13 "$S/seen" - | names > "$S/late"
rm -f "$S/sent" "$S/gone"
if [ "$FRESH" = 1 ]; then
  tar -xpf - -C / || exit 98
else
  cat > "$S/sending" && tar -xpf "$S/sending" -C / .sync/gone || exit 98
  tr '\n' '\0' < "$S/gone" | xargs -0 -r rm -f --
  tar -xpf "$S/sending" --recursive-unlink -C / || exit 98
  rm -f "$S/sending"
fi
listed > "$S/after"
awk 'FILENAME == ARGV[1] { sent[$0]; next }
  FILENAME == ARGV[2] { if (!($0 in sent)) late[$0]; next }
  { name = substr($0, index($0, "|") + 1); if (!(name in late)) print }' "$S/sent" "$S/late" "$S/after" > "$S/seen"
printf '%s' "$GENERATION" > "$S/generation"
"##;

const BRINGS: &str = r##"[ "$(cat "$S/generation" 2>/dev/null)" = "$GENERATION" ] || exit 97
listed > "$S/next"
comm -13 "$S/seen" "$S/next" | names > "$S/names"
if [ -n "$MOST" ]; then
  size=$(comm -13 "$S/seen" "$S/next" | awk 'index($0, "|" ENVIRON["PROTOTYPE"] "/") { all += $2 } END { printf "%d", all }')
  [ "$size" -le "$MOST" ] || { rm -f "$S/next"; exit 96; }
fi
names < "$S/seen" > "$S/before"
names < "$S/next" | comm -23 "$S/before" - > "$S/gone"
sed 's|^/||' "$S/names" | tr '\n' '\0' > "$S/members"
tar -cf - --ignore-failed-read --no-recursion -C / .sync/gone --null -T "$S/members" 2>/dev/null
exit 0
"##;

pub fn lays() -> String {
    format!("{LISTS}{LAYS}")
}

pub fn brings() -> String {
    format!("{LISTS}{BRINGS}")
}
