#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PLUGIN_UUID="app.twir.streamdeck"
PLUGIN_DIR="${OPENDECK_PLUGINS_DIR:-$HOME/.config/opendeck/plugins}/${PLUGIN_UUID}.sdPlugin"
BUILD_PROFILE="${BUILD_PROFILE:-release}"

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
cp "$TARGET_DIR/twir-streamdeck-plugin" "$PLUGIN_DIR/bin/twir-streamdeck-plugin"
chmod +x "$PLUGIN_DIR/bin/twir-streamdeck-plugin"

echo "==> Installed ${PLUGIN_UUID}.sdPlugin to: ${PLUGIN_DIR}"
echo "    Restart OpenDeck (or reload plugins) to pick up the new Twir category on your Fifine D6."
echo "    Tip: you can also test the standalone Web Configurator via:"
echo "         $PLUGIN_DIR/bin/twir-streamdeck-plugin --studio"
