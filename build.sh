#!/bin/bash
set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"

echo "=== Building SRE DevOps Assistant Chrome Extension ==="

# Compile Tailwind CSS v4 + DaisyUI 5 and bundle Lucide icons
echo "[0/3] Compiling Tailwind CSS + Lucide icons..."
mkdir -p "$SCRIPT_DIR/popup/dist"
(cd "$SCRIPT_DIR/popup" && npx @tailwindcss/cli -i style/input.css -o dist/tailwind.css --minify 2>&1)
(cd "$SCRIPT_DIR/popup" && NODE_PATH=./node_modules npx esbuild ../js/icons.js --bundle --outfile=dist/icons.js --format=iife --minify)

# Build popup (Leptos CSR → WASM)
echo "[1/3] Building popup with Trunk..."
(cd "$SCRIPT_DIR/popup" && trunk build --release)

# Copy JS bridge files and DNR rules into dist
echo "[2/3] Copying JS bridge files..."
cp "$SCRIPT_DIR/js/background.js" "$SCRIPT_DIR/popup/dist/"
cp "$SCRIPT_DIR/js/content_bridge.js" "$SCRIPT_DIR/popup/dist/"
cp "$SCRIPT_DIR/popup/ollama-rules.json" "$SCRIPT_DIR/popup/dist/"

# Optimize WASM (reference-types enabled to keep anyref table intact)
echo "[2b/3] Optimizing WASM..."
wasm-opt --enable-reference-types -Oz \
  "$SCRIPT_DIR/popup/dist/sre-agents-popup_bg.wasm" \
  -o "$SCRIPT_DIR/popup/dist/sre-agents-popup_bg.wasm"

# Fix wasm-bindgen export bug: __wbindgen_externrefs is exported pointing to
# table $0 (funcref) but the WASM code uses table $1 (anyref) for all
# table.get/table.set operations. Patch the export to point to table $1.
echo "[2c/3] Patching __wbindgen_externrefs export (table \$0→\$1)..."
uv run python - "$SCRIPT_DIR/popup/dist/sre-agents-popup_bg.wasm" <<'PYEOF'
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
                # 0 and 1 both encode as a single LEB128 byte — safe replacement
                data[idx_pos] = 0x01
                patched = True
                print("  __wbindgen_externrefs: table $0 (funcref) → table $1 (anyref)")
        break
    pos = section_end

if not patched:
    print("  WARNING: __wbindgen_externrefs export not found or already correct")
wasm_path.write_bytes(bytes(data))
PYEOF

# Extract Trunk-injected inline <script type="module"> to an external file.
# Chrome MV3 CSP blocks all inline scripts; Trunk always injects the WASM
# init as an inline module script, so we must move it out post-build.
echo "[3/3] Extracting inline WASM init script → dist/wasm-init.js..."
uv run python - "$SCRIPT_DIR/popup/dist" <<'PYEOF'
import re, pathlib, sys

dist = pathlib.Path(sys.argv[1])
html_path = dist / "index.html"
html = html_path.read_text()

pattern = re.compile(r'<script type="module">(.*?)</script>', re.DOTALL)
match = pattern.search(html)
if not match:
    print("WARNING: no inline <script type=\"module\"> found — skipping extraction")
    sys.exit(0)

script_content = match.group(1).strip()
(dist / "wasm-init.js").write_text(script_content + "\n")

patched = html[:match.start()] + '<script type="module" src="/wasm-init.js"></script>' + html[match.end():]
html_path.write_text(patched)
print("Done.")
PYEOF

echo ""
echo "=== Build complete! ==="
echo "Load $SCRIPT_DIR/popup/dist/ in chrome://extensions/ (Developer Mode)"
