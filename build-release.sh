#!/bin/bash
# ============================================================================
# build-release.sh — Production build for Chrome Web Store publication
#
# Differences from build.sh (dev):
#   • Cleans dist/ before building (no stale files)
#   • Minifies background.js and content_bridge.js
#   • Validates required prerequisites before starting
#   • Verifies manifest.json version and required fields
#   • Packages dist/ into a chrome-store-ready .zip (excluding dev artifacts)
#   • Prints a final size report
#
# Usage:
#   ./build-release.sh
#   ./build-release.sh --skip-zip   # build only, do not create zip
#
# Prerequisites:
#   cargo + wasm-pack toolchain, trunk, wasm-opt, node + npx, uv
# ============================================================================
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
DIST_DIR="$SCRIPT_DIR/popup/dist"
ZIP_OUT="$SCRIPT_DIR/devops-assistant.zip"
SKIP_ZIP=false

# ── Parse arguments ──────────────────────────────────────────────────────────
for arg in "$@"; do
    case "$arg" in
        --skip-zip) SKIP_ZIP=true ;;
        *) echo "Unknown argument: $arg"; exit 1 ;;
    esac
done

# ── Colour helpers ───────────────────────────────────────────────────────────
RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'; NC='\033[0m'
ok()   { echo -e "${GREEN}  ✓${NC} $*"; }
warn() { echo -e "${YELLOW}  ⚠${NC} $*"; }
die()  { echo -e "${RED}  ✗ FATAL:${NC} $*"; exit 1; }

echo "╔══════════════════════════════════════════════════════════════╗"
echo "║  SRE DevOps Assistant — Chrome Web Store Release Build      ║"
echo "╚══════════════════════════════════════════════════════════════╝"

# ── Step 0: Validate prerequisites ──────────────────────────────────────────
echo ""
echo "[0/5] Checking prerequisites..."

check_cmd() {
    command -v "$1" &>/dev/null || die "'$1' not found. $2"
}

check_cmd "cargo"    "Install Rust: https://rustup.rs"
check_cmd "trunk"    "Install: cargo install trunk"
check_cmd "wasm-opt" "Install: apt install binaryen  OR  brew install binaryen"
check_cmd "uv"       "Install uv: https://docs.astral.sh/uv/getting-started/installation/"
check_cmd "node"     "Install Node.js: https://nodejs.org"
check_cmd "npx"      "Install Node.js (npx is bundled)"

# Check wasm32 target is installed
if ! rustup target list --installed 2>/dev/null | grep -q "wasm32-unknown-unknown"; then
    die "WASM target not installed. Run: rustup target add wasm32-unknown-unknown"
fi

ok "All prerequisites present"

# ── Step 1: Clean dist ───────────────────────────────────────────────────────
echo ""
echo "[1/5] Cleaning dist/..."
rm -rf "$DIST_DIR"
mkdir -p "$DIST_DIR"
ok "dist/ cleaned"

# ── Step 2: CSS + icons ──────────────────────────────────────────────────────
echo ""
echo "[2/5] Compiling Tailwind CSS (minified) + Lucide icons (minified)..."
(cd "$SCRIPT_DIR/popup" && npx @tailwindcss/cli -i style/input.css -o dist/tailwind.css --minify 2>&1)
(cd "$SCRIPT_DIR/popup" && NODE_PATH=./node_modules npx esbuild ../js/icons.js \
    --bundle \
    --outfile=dist/icons.js \
    --format=iife \
    --minify \
    --tree-shaking=true)
ok "CSS: $(du -sh "$DIST_DIR/tailwind.css" | cut -f1)   Icons: $(du -sh "$DIST_DIR/icons.js" | cut -f1)"

# ── Step 3: WASM (Leptos popup) ──────────────────────────────────────────────
echo ""
echo "[3/5] Building Leptos popup with Trunk (--release)..."
(cd "$SCRIPT_DIR/popup" && trunk build -q --release)
ok "Trunk build complete"

# ── Step 4: JS bridge + assets ───────────────────────────────────────────────
echo ""
echo "[4/5] Minifying JS bridge files and copying assets..."

# Minify background.js (service worker)
(cd "$SCRIPT_DIR" && NODE_PATH=popup/node_modules npx esbuild js/background.js \
    --bundle=false \
    --minify \
    --outfile="$DIST_DIR/background.js")

# Minify content_bridge.js (content script — must remain non-module for MV3)
(cd "$SCRIPT_DIR" && NODE_PATH=popup/node_modules npx esbuild js/content_bridge.js \
    --bundle=false \
    --minify \
    --outfile="$DIST_DIR/content_bridge.js")

# Copy DNR rules (not minifiable, already compact JSON)
cp "$SCRIPT_DIR/popup/ollama-rules.json" "$DIST_DIR/"

ok "background.js:     $(du -sh "$DIST_DIR/background.js"     | cut -f1)"
ok "content_bridge.js: $(du -sh "$DIST_DIR/content_bridge.js" | cut -f1)"

# ── Step 4b: Optimize WASM ───────────────────────────────────────────────────
echo ""
echo "[4b/5] Optimizing WASM with wasm-opt -Oz..."
WASM_FILE="$DIST_DIR/sre-agents-popup_bg.wasm"
WASM_BEFORE=$(wc -c < "$WASM_FILE")

wasm-opt --enable-reference-types -Oz "$WASM_FILE" -o "$WASM_FILE"

WASM_AFTER=$(wc -c < "$WASM_FILE")
SAVING=$(( (WASM_BEFORE - WASM_AFTER) * 100 / WASM_BEFORE ))
ok "WASM: ${WASM_BEFORE} → ${WASM_AFTER} bytes  (saved ${SAVING}%)"

# ── Step 4c: Patch __wbindgen_externrefs export (table $0 → $1) ─────────────
echo ""
echo "[4c/5] Patching __wbindgen_externrefs export (table \$0 → \$1)..."
uv run python - "$WASM_FILE" <<'PYEOF'
import sys, pathlib

def leb128_decode(data, pos):
    result, shift = 0, 0
    while True:
        b = data[pos]; pos += 1
        result |= (b & 0x7F) << shift; shift += 7
        if not (b & 0x80): break
    return result, pos

wasm_path = pathlib.Path(sys.argv[1])
data = bytearray(wasm_path.read_bytes())
pos = 8  # skip magic + version
patched = False

while pos < len(data):
    sid = data[pos]; pos += 1
    ssize, pos = leb128_decode(data, pos)
    section_end = pos + ssize
    if sid == 7:  # export section
        cnt, pos = leb128_decode(data, pos)
        for _ in range(cnt):
            name_len, pos = leb128_decode(data, pos)
            name = data[pos:pos+name_len].decode('utf-8'); pos += name_len
            kind = data[pos]; pos += 1
            idx_pos = pos
            idx, pos = leb128_decode(data, pos)
            if name == "__wbindgen_externrefs" and kind == 0x01 and idx == 0:
                data[idx_pos] = 0x01
                patched = True
                print("  __wbindgen_externrefs: table $0 (funcref) → table $1 (anyref)")
        break
    pos = section_end

if not patched:
    print("  WARNING: __wbindgen_externrefs export not found or already correct")
wasm_path.write_bytes(bytes(data))
PYEOF

# ── Step 4d: Extract inline WASM init script ─────────────────────────────────
echo ""
echo "[4d/5] Extracting inline WASM init script (MV3 CSP compliance)..."
uv run python - "$DIST_DIR" <<'PYEOF'
import re, pathlib, sys

dist = pathlib.Path(sys.argv[1])
html_path = dist / "index.html"
html = html_path.read_text()

pattern = re.compile(r'<script type="module">(.*?)</script>', re.DOTALL)
match = pattern.search(html)
if not match:
    print("  WARNING: no inline <script type=\"module\"> found — skipping extraction")
    sys.exit(0)

script_content = match.group(1).strip()
(dist / "wasm-init.js").write_text(script_content + "\n")

patched = html[:match.start()] + '<script type="module" src="/wasm-init.js"></script>' + html[match.end():]
html_path.write_text(patched)
print("  Extracted wasm-init.js and patched index.html")
PYEOF

# ── Step 5: Validate manifest.json ───────────────────────────────────────────
echo ""
echo "[5/5] Validating manifest.json..."
MANIFEST="$DIST_DIR/manifest.json"
if [[ ! -f "$MANIFEST" ]]; then
    die "manifest.json not found in dist/ — Trunk may not have copied it"
fi

uv run python - "$MANIFEST" <<'PYEOF'
import json, sys

path = sys.argv[1]
with open(path) as f:
    m = json.load(f)

errors = []
required = ["manifest_version", "name", "version", "description"]
for field in required:
    if field not in m:
        errors.append(f"Missing required field: '{field}'")

if m.get("manifest_version") != 3:
    errors.append(f"manifest_version must be 3, got {m.get('manifest_version')!r}")

version = m.get("version", "")
parts = version.split(".")
if not (1 <= len(parts) <= 4) or not all(p.isdigit() for p in parts):
    errors.append(f"'version' must be dotted integers (e.g. '1.0.0'), got {version!r}")

if errors:
    for e in errors:
        print(f"  ✗ {e}")
    sys.exit(1)

print(f"  ✓ Manifest v{m['manifest_version']}  name={m['name']!r}  version={version!r}")
PYEOF

ok "manifest.json is valid"

# ── Package as ZIP for Chrome Web Store ──────────────────────────────────────
if [[ "$SKIP_ZIP" == "false" ]]; then
    echo ""
    echo "[zip] Creating Chrome Web Store package..."
    rm -f "$ZIP_OUT"

    # Exclude: source maps, .DS_Store, thumbs, any leftover dev files
    (cd "$DIST_DIR" && zip -r "$ZIP_OUT" . \
        --exclude "*.map" \
        --exclude ".DS_Store" \
        --exclude "Thumbs.db" \
        --exclude "__MACOSX/*" \
        2>&1)

    ZIP_SIZE=$(du -sh "$ZIP_OUT" | cut -f1)
    ok "Package: $ZIP_OUT  ($ZIP_SIZE)"
fi

# ── Final size report ────────────────────────────────────────────────────────
echo ""
echo "══════════════════════════════════════════════════════════════"
echo "  Release build complete"
echo "══════════════════════════════════════════════════════════════"
echo ""
echo "  dist/ contents:"
du -sh "$DIST_DIR"/* 2>/dev/null | sort -h | sed 's/^/    /'
echo ""
echo "  Total dist/ size: $(du -sh "$DIST_DIR" | cut -f1)"
if [[ "$SKIP_ZIP" == "false" ]]; then
    echo "  Chrome Web Store zip: devops-assistant.zip  ($(du -sh "$ZIP_OUT" | cut -f1))"
fi
echo ""
echo "  Next steps:"
echo "    1. Test: load $DIST_DIR in chrome://extensions/ (Developer Mode)"
echo "    2. Publish: upload $ZIP_OUT to https://chrome.google.com/webstore/devconsole"
echo ""
