#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
app="${1:-$HOME/Applications/Parley Message.app}"
cli="${PARLEY_CLI:-$HOME/.local/bin/parley}"
if [[ ! -x "$cli" || -e "$app" ]]; then
    echo "Provide an installed PARLEY_CLI and a new app path." >&2
    exit 1
fi
tmpdir="$(mktemp -d)"
trap 'rm -rf "$tmpdir"' EXIT
stage="$tmpdir/Parley Message.app"
mkdir -p "$stage/Contents/"{MacOS,Resources}
swiftc -O -swift-version 5 -enable-bare-slash-regex Parley.swift Composer.swift -o "$stage/Contents/MacOS/ParleyMessage"
install -m 755 "$cli" "$stage/Contents/Resources/parley"
info="$stage/Contents/Info.plist"
plutil -create xml1 "$info"
plutil -insert CFBundleIdentifier -string com.parley.message "$info"
plutil -insert CFBundleExecutable -string ParleyMessage "$info"
plutil -insert CFBundleName -string "Parley Message" "$info"
plutil -insert CFBundlePackageType -string APPL "$info"
plutil -insert NSHighResolutionCapable -bool YES "$info"
if [[ -n "${PARLEY_ALIASES:-}" ]]; then
    plutil -insert ParleyAliases -json "$PARLEY_ALIASES" "$info"
fi
if [[ -n "${PARLEY_REPLY_TO:-}" ]]; then
    plutil -insert ParleyReplyTo -string "$PARLEY_REPLY_TO" "$info"
fi
codesign --force --sign - "$stage"
mkdir -p "$(dirname "$app")"
mv "$stage" "$app"
