# SRE DevOps Assistant — Chrome Extension

A multi-agent SRE/DevOps copilot built as a Chrome extension with **Rust + WASM + Leptos 0.8 + Trunk**. Features a hybrid JSON Schema + LLM validation system that replaces struct-based validation with a more maintainable and extensible approach.

## Features

### Core Capabilities

- **LLM Chat** — Multi-provider chat (Anthropic, OpenAI, Ollama) with conversation history
- **Hybrid YAML Validation** — JSON Schema validation + deterministic repair + LLM fallback for ambiguous errors
- **Semantic Warnings** — Declarative rule engine for best-practice checks (replicas=1, no resource limits, :latest tag, etc.)
- **Page Extraction** — Extract DOM content from the active tab via content script + background service worker

### Supported Configuration Types

| Category | Types |
|----------|-------|
| **Kubernetes** | Deployment, Service, ConfigMap, Secret, Ingress, HPA, CronJob, Job, PVC, NetworkPolicy, StatefulSet, DaemonSet, RBAC (Role, ClusterRole, RoleBinding, ClusterRoleBinding), ServiceAccount |
| **CI/CD** | GitLab CI, GitHub Actions |
| **Containers** | Docker Compose |
| **Monitoring** | Prometheus, Alertmanager |
| **Configuration** | Helm values, Ansible playbooks |
| **API** | OpenAPI/Swagger |

## Architecture

### Hybrid Validation Pipeline

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                              YAML Input                                      │
│                                  ↓                                           │
│  Stage 1: Syntax (serde_yaml) — Parse → serde_json::Value                   │
│                                  ↓                                           │
│  Stage 2: Type Detection — apiVersion+kind → schema URL                     │
│                                  ↓                                           │
│  Stage 3: JSON Schema Validation — Fetch schema (cache → remote → bundled)  │
│                                  ↓                                           │
│  Stage 4: Deterministic Repair — Type coercion, remove extra props, fill    │
│                                  ↓                                           │
│  Stage 5: Semantic Rules — Declarative best-practice warnings               │
│                                  ↓                                           │
│  Stage 6: LLM Fallback — For ambiguous errors (enum, required fields)       │
│                                  ↓                                           │
│                         RepairResult / ValidationResult                      │
└─────────────────────────────────────────────────────────────────────────────┘
```

### Schema Registry

Schemas are fetched from:
- **Kubernetes**: `kubernetesjsonschema.dev` (version-aware: v1.29, v1.30, etc.)
- **CI/CD & Configs**: `schemastore.org`
- **Offline Fallback**: Bundled minimal schemas embedded in WASM binary

### Workspace Structure

```
sre-agents-rs/
├── shared/                    # Common types and schema system
│   ├── src/
│   │   ├── schema/           # JSON Schema registry, resolver, bundled schemas
│   │   ├── rules/            # Declarative rule engine for semantic warnings
│   │   ├── models/           # Conversation, Message, ValidationSession
│   │   ├── llm/              # ChatMessage, LlmProvider, LlmConfig
│   │   └── storage.rs        # IndexedDB store names, chrome.storage keys
│   └── Cargo.toml            # jsonschema, jsonpath-rust, getrandom deps
│
├── popup/                     # Leptos CSR UI (Trunk-compiled to WASM)
│   ├── src/
│   │   ├── components/       # Chat, sidebar, YAML editor, settings
│   │   ├── services/
│   │   │   ├── schema_validator.rs  # Hybrid validator + repair
│   │   │   ├── supervisor.rs        # LLM integration for ambiguous errors
│   │   │   ├── llm_client.rs        # Multi-provider HTTP client
│   │   │   └── storage.rs           # IndexedDB + chrome.storage
│   │   └── state/            # AppState with RwSignals
│   ├── manifest.json         # Manifest V3 with wasm-unsafe-eval CSP
│   └── Trunk.toml            # filehash=false (required for Chrome)
│
├── js/
│   ├── background.js         # Service worker — message relay, schema fetch
│   └── content_bridge.js     # Content script — DOM extraction
│
└── build.sh                  # Orchestration: trunk build + copy JS
```

## Prerequisites

```sh
# Rust stable + WASM target
rustup target add wasm32-unknown-unknown

# Trunk build tool
cargo install trunk

# Optional: formatter for Leptos view! macros
cargo install leptosfmt
```

## Build & Development

```sh
# Full extension build (popup + JS files → popup/dist/)
./build.sh

# Development server with hot-reload
cd popup && trunk serve

# Production build (popup only)
cd popup && trunk build -q --release

# Check / lint
cargo check -q
cargo clippy -q

# Tests
cargo test

# Format Leptos view! macros
leptosfmt popup/src/**/*.rs
```

## Loading in Chrome

1. Open `chrome://extensions/`
2. Enable **Developer Mode**
3. Click **Load unpacked** → select `popup/dist/`

## Components

### Popup UI (Leptos CSR)

| Component | Description |
|-----------|-------------|
| `ChatContainer` | Message history with auto-scroll, typing indicator |
| `MessageBubble` | Markdown rendering (pulldown-cmark) with agent badges |
| `InputBar` | Auto-resize textarea, Enter-to-send, prefix command hints |
| `YamlEditor` | Paste/validate workflow with `ValidationResultView` |
| `ApiConfig` | LLM provider/key/model settings |
| `ConversationList` | Sidebar with navigation |

### Services

| Service | Description |
|---------|-------------|
| `schema_validator.rs` | Hybrid JSON Schema + rules validation with deterministic repair |
| `supervisor.rs` | Routes to agents, handles LLM fallback for ambiguous errors |
| `llm_client.rs` | Multi-provider HTTP client (Anthropic/OpenAI/Ollama) |
| `storage.rs` | IndexedDB + chrome.storage wrappers |
| `chrome_bridge.rs` | Page HTML extraction via background service worker |

### Schema Module (`shared/src/schema/`)

| File | Purpose |
|------|---------|
| `registry.rs` | Schema URL mapping, caching, version-aware K8s schemas |
| `resolver.rs` | Type detection from YAML content (apiVersion+kind → YamlType) |
| `bundled.rs` | Embedded minimal schemas for offline operation |

### Rules Module (`shared/src/rules/`)

| File | Purpose |
|------|---------|
| `engine.rs` | Rule evaluation with JSONPath-like conditions |
| `loader.rs` | Load built-in rules from YAML |

## Semantic Warning Rules

Built-in rules for best-practice warnings:

| Rule ID | Condition | Warning |
|---------|-----------|---------|
| `k8s/replicas-1` | `$.spec.replicas == 1` | Single replica — consider >=2 for HA |
| `k8s/no-resource-limits` | `resources.limits == null` | May cause OOM kills |
| `k8s/no-liveness-probe` | `livenessProbe == null` | Won't detect hangs |
| `k8s/latest-image-tag` | `image contains ":latest"` | Pin specific version |
| `k8s/privileged-container` | `privileged == true` | Security risk |
| `k8s/service-type-loadbalancer` | `type == "LoadBalancer"` | Cost implications |

## LLM Integration

### Repair Flow

1. **Deterministic errors** (type mismatch, extra properties) → Auto-fixed
2. **Ambiguous errors** (enum values, missing required fields) → LLM assistance requested
3. LLM returns JSON with fixes: `{"fixes": [{"path": "...", "value": ..., "reasoning": "..."}]}`
4. Fixes are applied and re-validated

### Prefix Commands

| Command | Action |
|---------|--------|
| `/validate [yaml]` | Validate YAML (inline or from active tab) |
| `/logs [query]` | Log analysis via LLM |
| `/docs [query]` | Documentation search via LLM |

## Chrome Extension Notes

- `manifest.json` must include `"wasm-unsafe-eval"` in CSP — Chrome requires this for WASM
- `Trunk.toml` must have `filehash = false` — Chrome extensions need predictable filenames
- Popup cannot access active tab DOM directly — uses `chrome.scripting.executeScript` via JS bridge
- WASM doesn't work in content scripts (page CSP blocks it) — plain JS + message passing instead
- Schema fetching goes through background service worker to avoid CORS issues

## Tech Stack

| Layer | Technology |
|-------|-----------|
| UI framework | [Leptos 0.8](https://github.com/leptos-rs/leptos) (CSR) |
| Build tool | [Trunk](https://trunkrs.dev/) |
| Compile target | `wasm32-unknown-unknown` |
| Schema validation | [jsonschema 0.18](https://github.com/Stranger6667/jsonschema-rs) |
| Rule engine | Custom with JSONPath-like conditions |
| Markdown | [pulldown-cmark](https://github.com/raphlinus/pulldown-cmark) |
| Serialization | serde + serde_json + serde_yaml |
| IndexedDB | [rexie 0.6](https://github.com/devashishdxt/rexie) |

## Code Reduction

The hybrid schema system significantly reduces code complexity:

| Component | Before | After | Reduction |
|-----------|--------|-------|-----------|
| K8s models | ~1,630 lines | 0 lines | -100% |
| Validation logic | ~1,600 lines | ~500 lines | -69% |
| **Total** | ~3,230 lines | ~500 lines | **-85%** |

## Extending with New YAML Types

To add support for a new YAML type:

1. Add schema URL to `shared/src/schema/registry.rs`:
   ```rust
   ("my-type", "https://json.schemastore.org/my-type.json"),
   ```

2. Add type detection in `shared/src/schema/resolver.rs`:
   ```rust
   if obj.contains_key("myMarkerField") {
       return YamlType::MyType;
   }
   ```

3. Optionally add bundled schema in `shared/src/schema/bundled.rs` for offline support

4. Optionally add semantic rules in `shared/src/rules/loader.rs`

**No struct definitions needed** — schemas are loaded and validated at runtime.

## License

MIT
