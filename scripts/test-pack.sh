#!/bin/sh
# Checks pack.sh on the sample: what the file holds, its hash, and that no
# path of this machine is in it. Needs macOS.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail() { echo "test-pack: $1" >&2; exit 1; }

"$root/scripts/pack.sh" "$root/examples/hello" "$work/out" >/dev/null
file="$work/out/aura.hello-0.1.0.auraext"
[ -f "$file" ] || fail "no $file"
(cd "$work/out" && shasum -a 256 -c aura.hello-0.1.0.auraext.sha256 >/dev/null) || fail "hash"
listed=$(zipinfo -1 "$file" | grep -v '/$' | LC_ALL=C sort | tr '\n' ' ')
want="extension/LICENSE extension/bin/darwin-arm64/hello extension/package.json "
[ "$listed" = "$want" ] || fail "holds: $listed"
unzip -q "$file" -d "$work/in"
[ -x "$work/in/extension/bin/darwin-arm64/hello" ] || fail "program not executable"
if grep -r -a -q -e "$HOME" -e "$root" "$work/in"; then fail "a path of this machine is in the file"; fi

# A folder with a path of a user or a key in a file is not packed, also when
# the file is reached through a link, and nothing is left behind.
mkdir -p "$work/bad/themes"
printf '{"name":"bad","publisher":"aura","version":"0.1.0"}' >"$work/bad/package.json"
refused() {
    if "$root/scripts/pack.sh" "$work/bad" "$work/refused" >/dev/null 2>&1; then fail "packed $1"; fi
    [ ! -e "$work/refused" ] || fail "left something of $1"
}
printf 'see /Users/someone/notes\n' >"$work/bad/README.md"
refused "a user's path"
printf 'see /Volumes/disk/notes\n' >"$work/bad/README.md"
refused "a disk's path"
printf -- '-----BEGIN OPENSSH PRIVATE KEY-----\n' >"$work/bad/README.md"
refused "a key"
printf 'fine\n' >"$work/bad/README.md"
printf 'see /Users/someone/notes\n' >"$work/private.txt"
ln -s "$work/private.txt" "$work/bad/themes/linked.json"
refused "a user's path behind a link"
rm "$work/bad/themes/linked.json"

# A folder with no program is packed as it is.
# Hidden files stay out and a linked license goes in as a file.
printf 'KEY=1\n' >"$work/bad/themes/.env"
printf 'MIT\n' >"$work/license.txt"
ln -s ../license.txt "$work/bad/LICENSE"
"$root/scripts/pack.sh" "$work/bad" "$work/out" >/dev/null
listed=$(zipinfo -1 "$work/out/aura.bad-0.1.0.auraext" | grep -v '/$' | LC_ALL=C sort | tr '\n' ' ')
want="extension/LICENSE extension/README.md extension/package.json "
[ "$listed" = "$want" ] || fail "declarative file holds: $listed"

# The path of a path dependency beside the workspace is not in the program.
mkdir -p "$work/ext/src" "$work/lib/src"
printf '[package]\nname = "lib"\nversion = "0.1.0"\nedition = "2024"\n' >"$work/lib/Cargo.toml"
printf '#[inline(never)]\npub fn at() -> &%sstatic str { file!() }\n' "'" >"$work/lib/src/lib.rs"
printf '[package]\nname = "ext"\nversion = "0.1.0"\nedition = "2024"\n[dependencies]\nlib = { path = "../lib" }\n[workspace]\n' >"$work/ext/Cargo.toml"
printf 'fn main() { println!("{}", lib::at()) }\n' >"$work/ext/src/main.rs"
printf '{"name":"ext","publisher":"aura","version":"0.1.0","aura":{"main":{"darwin-arm64":["bin/darwin-arm64/ext"]}}}' >"$work/ext/package.json"
"$root/scripts/pack.sh" "$work/ext" "$work/out" >/dev/null 2>&1 || fail "a path dependency"
unzip -q "$work/out/aura.ext-0.1.0.auraext" -d "$work/dep"
if grep -r -a -q -F -e "$(cd "$work" && pwd -P)" "$work/dep"; then fail "the path of a dependency is in the file"; fi
echo "test-pack: ok"
