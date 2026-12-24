#!/bin/sh
# Builds an extension and writes <publisher>.<name>-<version>.auraext and its
# .sha256. An .auraext is a zip with everything under extension/.
#
#   scripts/pack.sh <extension folder> [output folder]
#
# The output folder defaults to <extension folder>/dist. Needs macOS and Rust.
# The program of each aura.main.darwin-* key is the binary of that file name in
# the folder's Cargo package.
set -eu
unset CDPATH
[ $# -ge 1 ] || { echo "usage: pack.sh <extension folder> [output folder]" >&2; exit 2; }
folder=$(cd "$1" && pwd)
out=${2:-$folder/dist}
fail() { echo "pack.sh: $1" >&2; exit 1; }
[ -f "$folder/package.json" ] || fail "no package.json in $folder"

# One value of package.json, or nothing.
read_json() { plutil -extract "$1" raw -o - "$folder/package.json" 2>/dev/null || true; }

publisher=$(read_json publisher)
name=$(read_json name)
version=$(read_json version)
for part in "$publisher" "$name" "$version"; do
    case $part in
        '' | -* | *[!A-Za-z0-9.+-]*) fail "package.json needs a publisher, name and version" ;;
    esac
done

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/extension"

# Fails when a file to be packed matches: holds <what> <grep pattern options>.
holds() {
    what=$1
    shift
    status=0
    LC_ALL=C grep -r -a -l "$@" "$stage/extension" >"$stage/found" || status=$?
    [ "$status" -eq 1 ] || fail "$what in: $(sed "s|^$stage/extension/||" "$stage/found" | tr '\n' ' ')"
}

workspace=$folder
if manifest=$(cd "$folder" && cargo locate-project --workspace --message-format plain 2>/dev/null); then
    workspace=$(dirname "$manifest")
fi

# Links are followed here, so that the checks read what zip packs.
for extra in package.json README.md CHANGELOG.md LICENSE NOTICES.md icon.png \
    language-configuration.json themes snippets syntaxes; do
    if [ -e "$folder/$extra" ]; then
        cp -RL "$folder/$extra" "$stage/extension/"
    fi
done
# A sample inside a workspace takes the workspace's license.
if [ ! -e "$stage/extension/LICENSE" ] && [ -f "$workspace/LICENSE" ]; then
    cp "$workspace/LICENSE" "$stage/extension/"
fi
# .DS_Store, .env and the like are never part of an extension.
find "$stage/extension" -name '.*' -prune -exec rm -rf {} +
holds "a key or token" -E -e '-----BEGIN [A-Z ]*PRIVATE KEY' \
    -e 'gh[pousr]_[A-Za-z0-9]{36}' -e 'github_pat_[A-Za-z0-9_]{30}' \
    -e 'sk-ant-[A-Za-z0-9]' -e 'AKIA[0-9A-Z]{16}' -e 'xox[abprs]-[0-9]'

built=
for platform in darwin-arm64 darwin-x64; do
    program=$(read_json "aura.main.$platform.0")
    [ -n "$program" ] || continue
    case $platform in
        darwin-arm64) target=aarch64-apple-darwin ;;
        darwin-x64) target=x86_64-apple-darwin ;;
    esac
    bin=${program##*/}
    [ "$program" = "bin/$platform/$bin" ] || fail "aura.main.$platform must be bin/$platform/<program>"
    # No path of this machine goes into the program: the last prefix that
    # fits is the one used, and a path dependency beside the workspace is ../.
    sep=$(printf '\037')
    flags="--remap-path-prefix=$HOME=~${sep}--remap-path-prefix=$(dirname "$workspace")=.."
    flags="$flags${sep}--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"
    flags="$flags${sep}--remap-path-prefix=$workspace=.${sep}-Cstrip=symbols"
    (cd "$folder" && CARGO_ENCODED_RUSTFLAGS=$flags cargo build --release --target "$target" --bin "$bin")
    targets=$(cd "$folder" && cargo metadata --format-version 1 --no-deps |
        plutil -extract target_directory raw -o - -)
    mkdir -p "$stage/extension/bin/$platform"
    cp "$targets/$target/release/$bin" "$stage/extension/bin/$platform/$bin"
    chmod 755 "$stage/extension/bin/$platform/$bin"
    built=yes
done
if [ -z "$built" ] && plutil -extract aura.main json -o - "$folder/package.json" >/dev/null 2>&1; then
    fail "aura.main names no darwin-arm64 or darwin-x64 program"
fi

holds "a path of this machine" -F -e /Users/ -e /Volumes/ -e "$HOME" -e "$workspace"

file="$publisher.$name-$version.auraext"
(cd "$stage" && zip -q -r -X "$file" extension && shasum -a 256 "$file" >"$file.sha256")
mkdir -p "$out"
mv "$stage/$file" "$stage/$file.sha256" "$out/"
echo "$out/$file"
