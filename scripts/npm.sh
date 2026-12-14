#!/bin/sh
set -eu

fail() {
  echo "npm: $*" >&2
  exit 1
}

root=$(cd "$(dirname "$0")/.." && pwd)
engines=${1:-$root/dist/engine}
out=${2:-$root/dist/npm}
name=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$root/brand.toml")
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml")
sdk=$root/sdk/typescript
platforms="darwin-arm64 darwin-x64 linux-arm64 linux-x64"

[ -n "$name" ] || fail "brand.toml names no program; give it name = \"<name>\""
[ -n "$version" ] || fail "Cargo.toml has no [workspace.package] version"
[ -f "$sdk/dist/src/index.js" ] || fail "the SDK is not built; run npm ci and npm run build in sdk/typescript"

rm -rf "$out"
mkdir -p "$out"

packaged=0
for platform in $platforms; do
  program="$engines/$platform/$name-engine"
  [ -f "$program" ] || continue
  os=$(printf "%s" "$platform" | cut -d- -f1)
  cpu=$(printf "%s" "$platform" | cut -d- -f2)
  folder="$out/sdk-$platform"
  mkdir -p "$folder/bin"
  cp "$program" "$folder/bin/$name-engine"
  chmod 755 "$folder/bin/$name-engine"
  printf '{\n  "name": "@%s/sdk-%s",\n  "version": "%s",\n  "description": "The %s engine for %s, started by @%s/sdk.",\n  "license": "UNLICENSED",\n  "os": ["%s"],\n  "cpu": ["%s"],\n  "files": ["bin"],\n  "preferUnplugged": true\n}\n' \
    "$name" "$platform" "$version" "$name" "$platform" "$name" "$os" "$cpu" > "$folder/package.json"
  packaged=$((packaged + 1))
  echo "@$name/sdk-$platform $version -> $folder"
done

[ "$packaged" -gt 0 ] || fail "no engine in $engines/<platform>/$name-engine; build one with make engine"

optional=""
for platform in $platforms; do
  [ -z "$optional" ] || optional="$optional,"
  optional="$optional
    \"@$name/sdk-$platform\": \"$version\""
done

mkdir -p "$out/sdk/dist"
cp -R "$sdk/dist/src" "$out/sdk/dist/src"
cp "$sdk/README.md" "$out/sdk/README.md"
printf '{\n  "name": "@%s/sdk",\n  "version": "%s",\n  "description": "Build a channel on the %s engine: providers, agents, tools and hooks in TypeScript, the loop in the engine.",\n  "license": "UNLICENSED",\n  "type": "commonjs",\n  "main": "dist/src/index.js",\n  "types": "dist/src/index.d.ts",\n  "files": ["dist/src"],\n  "engines": { "node": ">=22" },\n  "optionalDependencies": {%s\n  }\n}\n' \
  "$name" "$version" "$name" "$optional" > "$out/sdk/package.json"
echo "@$name/sdk $version -> $out/sdk"
