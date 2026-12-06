#!/usr/bin/env bash
set -euo pipefail

binary="${1:-target/release/rustcord}"
identity="${RUSTCORD_SIGN_IDENTITY:-RustCord Code Signing}"
identifier="io.github.notlugozzi.rustcord"

keychain_args=()
[[ -n "${RUSTCORD_SIGN_KEYCHAIN:-}" ]] && keychain_args=(--keychain "$RUSTCORD_SIGN_KEYCHAIN")

codesign --force --sign "$identity" ${keychain_args[@]+"${keychain_args[@]}"} --identifier "$identifier" "$binary"
codesign --verify --verbose "$binary"
codesign --display --requirements - "$binary"
