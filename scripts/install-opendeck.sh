#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PLUGIN_UUID="app.twir.streamdeck"
BUILD_PROFILE="${BUILD_PROFILE:-release}"

OS_NAME="$(uname -s)"
ARCH_NAME="$(uname -m)"

case "$OS_NAME" in
  Linux)
    DEFAULT_PLUGINS_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/opendeck/plugins"
    case "$ARCH_NAME" in
      x86_64)
        BIN_NAME="twir-streamdeck-plugin-linux-x86_64"
        ;;
      *)
        echo "Error: unsupported Linux architecture '$ARCH_NAME' (manifest currently targets x86_64)." >&2
        exit 1
        ;;
    esac
    ;;
  Darwin)
    DEFAULT_PLUGINS_DIR="$HOME/Library/Application Support/opendeck/plugins"
    BIN_NAME="twir-streamdeck-plugin-macos"
    ;;
  *)
    echo "Error: unsupported OS '$OS_NAME' for install-opendeck.sh (use GitHub Releases on Windows)." >&2
    exit 1
    ;;
esac

PLUGIN_DIR="${OPENDECK_PLUGINS_DIR:-$DEFAULT_PLUGINS_DIR}/${PLUGIN_UUID}.sdPlugin"

echo "==> Building twir-streamdeck-plugin and twir-render-icons (${BUILD_PROFILE})..."
if [[ "$BUILD_PROFILE" == "release" ]]; then
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml" --release -p twir-deck-openaction
  TARGET_DIR="$ROOT_DIR/target/release"
else
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml" -p twir-deck-openaction
  TARGET_DIR="$ROOT_DIR/target/debug"
fi

echo "==> Rendering static .sdPlugin icons via twir-deck-render..."
"$TARGET_DIR/twir-render-icons" "$ROOT_DIR/plugin/icons"

echo "==> Assembling ${PLUGIN_DIR}..."
rm -rf "$PLUGIN_DIR"
mkdir -p "$PLUGIN_DIR/bin" "$PLUGIN_DIR/icons" "$PLUGIN_DIR/propertyInspector"

cp "$ROOT_DIR/plugin/manifest.json" "$PLUGIN_DIR/manifest.json"
cp "$ROOT_DIR/plugin/propertyInspector/index.html" "$PLUGIN_DIR/propertyInspector/index.html"
cp "$ROOT_DIR/plugin/icons/"*.png "$PLUGIN_DIR/icons/"
cp "$TARGET_DIR/twir-streamdeck-plugin" "$PLUGIN_DIR/bin/${BIN_NAME}"
chmod +x "$PLUGIN_DIR/bin/${BIN_NAME}"

echo "==> Installed ${PLUGIN_UUID}.sdPlugin to: ${PLUGIN_DIR}"
echo "    Restart OpenDeck (or reload plugins) to pick up the Twir category."
echo "    Tip: you can also test the standalone Web Configurator Studio via:"
echo "         \"$PLUGIN_DIR/bin/${BIN_NAME}\" --studio"
