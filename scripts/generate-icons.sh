#!/usr/bin/env bash
# ---------------------------------------------------------------------------
# generate-icons.sh
#
# Generates all required icon sizes from a single source PNG (≥ 1024×1024).
# Requires: cargo-tauri CLI  (cargo install tauri-cli)
#
# Usage:
#   ./scripts/generate-icons.sh assets/icon.png
# ---------------------------------------------------------------------------
set -euo pipefail

SOURCE="${1:-assets/icon.png}"

if [[ ! -f "$SOURCE" ]]; then
  echo "Error: source icon not found at '$SOURCE'"
  echo "Usage: $0 <path-to-source-png>"
  exit 1
fi

echo "Generating icons from: $SOURCE"
cargo tauri icon "$SOURCE"
echo "Icons generated in src-tauri/icons/"
