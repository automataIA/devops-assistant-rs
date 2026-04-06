# Testing Guide — SRE DevOps Assistant Chrome Extension

## Prerequisites

- Google Chrome (any recent version)
- Project built to `popup/dist/` (run `./build.sh` if not already done)

All sample YAML files are in [`examples/`](examples/).

---

## 1. Install the Extension in Chrome

1. Open Chrome and go to **`chrome://extensions/`**
2. Enable **Developer Mode** (top-right toggle)
3. Click **"Load unpacked"**
4. Select the folder: `/home/dio/sre-agents-rs/popup/dist/`
5. "SRE DevOps Assistant" appears in the list
6. Click the puzzle icon in the toolbar → **pin** the extension

> The extension opens as a **Side Panel**, not a popup.

> If you see CSP errors under "Errors": re-run `./build.sh` → click **Reload** (↺).

---

## 2. Navigation and Sidebar

1. Click the extension icon to open the Side Panel
2. Click **☰** (hamburger) to open the sidebar
3. From the sidebar you can access: **Chat**, **YAML Validator**, **Settings**, saved templates, and the theme toggle

---

## 3. Chat — LLM Streaming Test

### 3a. Configure the provider

1. Sidebar → **Settings**
2. Set Provider, API Key, and Model (e.g. `claude-sonnet-4-6`)
3. Click **Save**

### 3b. Incremental streaming *(new feature)*

1. Sidebar → **Chat**
2. Send any message, e.g. `What is a liveness probe?`
3. **Verify**: the response text appears gradually (SSE streaming), not all at once
4. A typing cursor is visible in the bubble during streaming

### 3c. Copy response *(new feature)*

1. Wait for the LLM response to complete
2. Hover over the bubble → a copy icon appears in the top-right corner
3. Click it
4. **Verify**: the icon becomes ✓ "Copied!" for 2 seconds; pasting into an external editor gives the full markdown text

---

## 4. YAML Validator Test

The validator works **fully offline** — no API key required.

### 4a. Import from raw page — basic case

1. Open Chrome and navigate to:
   ```
   https://raw.githubusercontent.com/ContainerSolutions/kubernetes-examples/master/Deployment/simple-deployment.yaml
   ```
2. Open the Side Panel → sidebar → **YAML Validator**
3. Click **"Import YAML from page"**
4. **Verify**: YAML loaded in the textarea, badge ✅ PASSED, type "K8s Deployment"

### 4b. Manual paste — valid YAML

1. Open [`examples/k8s-deployment-valid.yaml`](examples/k8s-deployment-valid.yaml) in a text editor
2. Copy all content
3. Sidebar → **YAML Validator** → click "Import YAML from page" to exit the empty screen, then clear the textarea and paste
4. **Verify**: badge ✅ PASSED, type "K8s Deployment", "Optimization Hints" section visible

### 4c. Manual paste — YAML with warnings

1. Open [`examples/k8s-deployment-warnings.yaml`](examples/k8s-deployment-warnings.yaml) and paste into the textarea
2. **Verify**: badge ✅ PASSED but **Warnings** ⚠ section present (replicas=1, :latest, no limits, no probes)

### 4d. Manual paste — YAML with structural errors

1. Open [`examples/k8s-deployment-errors.yaml`](examples/k8s-deployment-errors.yaml) and paste into the textarea
2. **Verify**: badge ❌ FAILED, red **Errors** section with per-field detail

### 4e. Re-import (type change)

1. With the textarea already visible from test 4a (K8s Deployment), navigate the browser to:
   ```
   https://raw.githubusercontent.com/kubernetes/kubernetes/master/test/fixtures/doc-yaml/user-guide/configmap/configmap.yaml
   ```
2. Click **Re-import** in the YAML Validator toolbar
3. **Verify**: content is replaced and the type badge changes from "K8s Deployment" to "K8s ConfigMap"

---

## 5. YAML Validation — All Examples

### 5a. Valid Deployment → [`examples/k8s-deployment-valid.yaml`](examples/k8s-deployment-valid.yaml)

**Expected result**:
- ✅ **PASSED** — green badge
- No errors, no warnings
- **Optimization Hints** 💡: `No securityContext set` (the file does not define securityContext)

### 5b. Deployment with warnings → [`examples/k8s-deployment-warnings.yaml`](examples/k8s-deployment-warnings.yaml)

**Expected result**:
- ✅ **PASSED** (structurally valid)
- **Warnings** ⚠: `replicas=1`, `:latest` image tag, no resource limits, no liveness/readiness probe
- **Optimization Hints** 💡: no resource requests, no securityContext

### 5c. Deployment with errors → [`examples/k8s-deployment-errors.yaml`](examples/k8s-deployment-errors.yaml)

**Expected result**:
- ❌ **FAILED** — red badge
- **Errors**: `replicas` must be integer, unknown field `unknownField`

### 5d. ConfigMap → [`examples/k8s-configmap.yaml`](examples/k8s-configmap.yaml)

**Expected result**: ✅ PASSED, detected type "K8s ConfigMap"

### 5e. GitLab CI → [`examples/gitlab-ci-pipeline.yaml`](examples/gitlab-ci-pipeline.yaml)

**Expected result**: ✅ PASSED, detected type "GitLab CI"

### 5f. GitHub Actions → [`examples/github-actions.yaml`](examples/github-actions.yaml)

**Expected result**: ✅ PASSED, detected type "GitHub Actions"

### 5g. Docker Compose → [`examples/docker-compose.yaml`](examples/docker-compose.yaml)

**Expected result**: ✅ PASSED, detected type "Docker Compose"

### 5h. Helm Values → [`examples/helm-values.yaml`](examples/helm-values.yaml)

**Expected result**: ✅ PASSED, detected type "Helm Values"

### 5i. Prometheus → [`examples/prometheus.yaml`](examples/prometheus.yaml)

**Expected result**: ✅ PASSED, detected type "Prometheus"

### 5j. Alertmanager → [`examples/alertmanager.yaml`](examples/alertmanager.yaml)

**Expected result**: ✅ PASSED, detected type "Alertmanager"

### 5k. Ansible → [`examples/ansible-playbook.yaml`](examples/ansible-playbook.yaml)

**Expected result**: ✅ PASSED, detected type "Ansible Playbook"

### 5l. Other supported K8s types

All should result in ✅ PASSED with the correct detected type:

| File | Expected type |
|---|---|
| [`k8s-hpa.yaml`](examples/k8s-hpa.yaml) | K8s HPA |
| [`k8s-ingress.yaml`](examples/k8s-ingress.yaml) | K8s Ingress |
| [`k8s-statefulset.yaml`](examples/k8s-statefulset.yaml) | K8s StatefulSet |
| [`k8s-daemonset.yaml`](examples/k8s-daemonset.yaml) | K8s DaemonSet |
| [`k8s-cronjob.yaml`](examples/k8s-cronjob.yaml) | K8s CronJob |
| [`k8s-job.yaml`](examples/k8s-job.yaml) | K8s Job |
| [`k8s-pvc.yaml`](examples/k8s-pvc.yaml) | K8s PVC |
| [`k8s-networkpolicy.yaml`](examples/k8s-networkpolicy.yaml) | K8s NetworkPolicy |
| [`k8s-role.yaml`](examples/k8s-role.yaml) | K8s Role |
| [`k8s-rolebinding.yaml`](examples/k8s-rolebinding.yaml) | K8s RoleBinding |

---

## 6. K8s Optimization Hints *(new feature)*

Hints are low-priority suggestions, visually distinct from warnings.

### 6a. imagePullPolicy: Always → [`examples/k8s-deployment-hints.yaml`](examples/k8s-deployment-hints.yaml)

The file has resource requests/limits and probes configured correctly, but uses `imagePullPolicy: Always` with a pinned image tag.

**Expected result**:
- ✅ **PASSED**
- No warnings
- **Optimization Hints** 💡:
  - `imagePullPolicy=Always adds latency to every pod start — use IfNotPresent with a pinned tag`
  - `No securityContext set — consider runAsNonRoot, readOnlyRootFilesystem, allowPrivilegeEscalation: false`

### 6b. No resource requests → [`examples/k8s-deployment-warnings.yaml`](examples/k8s-deployment-warnings.yaml)

The file has no `resources` block at all, so both requests and limits are missing.

**Expected result** (in the Hints section, in addition to warnings):
- `Container has no resource requests — scheduler cannot make optimal placement decisions`
- `No securityContext set`

---

## 7. Fix with AI and Diff View *(new feature)*

> Requires API key configured in Settings.

1. Load [`examples/k8s-deployment-errors.yaml`](examples/k8s-deployment-errors.yaml)
2. After validation, if the purple **"Needs LLM Assistance"** badge appears, click **"Fix with AI"**
3. **Verify**:
   - "AI repair in progress…" spinner appears
   - **Diff View** appears: removed lines in red, added lines in green
4. Click **Apply** → YAML updated in textarea and re-validated
5. Reload [`examples/k8s-deployment-errors.yaml`](examples/k8s-deployment-errors.yaml) and click **Discard** → diff disappears, textarea unchanged

---

## 8. Copy YAML *(new feature)*

1. Load any YAML (e.g. [`examples/k8s-configmap.yaml`](examples/k8s-configmap.yaml))
2. In the toolbar, click the copy icon (next to "Re-import")
3. **Verify**: icon becomes ✓ "Copied!" for 2 seconds
4. Paste in an external editor: content must exactly match the textarea

---

## 9. Dark/Light Theme *(new feature)*

1. Open the sidebar (☰)
2. Click the sun/moon button at the bottom
3. **Verify**: the entire UI changes theme immediately
4. Close and reopen the Side Panel
5. **Verify**: the chosen theme is persisted

---

## 10. Templates

### Save a template

1. Load [`examples/k8s-deployment-valid.yaml`](examples/k8s-deployment-valid.yaml)
2. Wait for the ✅ PASSED badge
3. Click **"Save Template"** (bookmark icon in the toolbar)
4. **Verify**: "✓ Saved to templates" for 3 seconds; template appears in sidebar

### Load a template

1. Click the template name in the sidebar
2. **Verify**: YAML Validator opens with the template content

### Delete a template

1. Click ✕ next to the template
2. **Verify**: disappears from sidebar and IndexedDB

---

## 11. Raw GitHub Test URLs

**K8s Deployment** — expected ✅ PASSED, type "K8s Deployment":
```
https://raw.githubusercontent.com/ContainerSolutions/kubernetes-examples/master/Deployment/simple-deployment.yaml
```

**K8s Service** — expected ✅ PASSED, type "K8s Service":
```
https://raw.githubusercontent.com/ContainerSolutions/kubernetes-examples/master/Service/service.yaml
```

**K8s ConfigMap** — expected ✅ PASSED, type "K8s ConfigMap":
```
https://raw.githubusercontent.com/kubernetes/kubernetes/master/test/fixtures/doc-yaml/user-guide/configmap/configmap.yaml
```

**GitLab CI (monorepo)** — expected ❌ FAILED with schema errors: the GitLab monorepo `.gitlab-ci.yml` uses advanced syntax (`<<` YAML merge keys, `include` with complex objects) that goes beyond standard structural validation. Useful for testing type detection and the "Fix with AI" flow, not for expecting a PASSED result:
```
https://raw.githubusercontent.com/gitlabhq/gitlabhq/master/.gitlab-ci.yml
```

> On GitHub, click **"Raw"** at the top right to get the `raw.githubusercontent.com/...` URL to use with "Import YAML from page".

---

## 12. Full Verification Checklist

| Feature | File / action | Expected result |
|---|---|---|
| **LLM Streaming** | Chat → send message | Text appears character by character |
| **Copy response** | Hover bubble → copy icon | ✓ "Copied!" for 2s |
| **Copy YAML** | Toolbar → copy icon | ✓ "Copied!" for 2s |
| **Fix with AI** | `k8s-deployment-errors.yaml` → "Fix with AI" | Red/green diff view |
| **Diff Apply** | Fix with AI → "Apply" | YAML updated and re-validated |
| **Diff Discard** | Fix with AI → "Discard" | Diff disappears, textarea unchanged |
| **Dark/light theme** | Sidebar → sun/moon toggle | UI changes theme immediately |
| **Theme persisted** | Change theme → reopen panel | Theme remembered |
| **Valid Deployment** | `k8s-deployment-valid.yaml` | ✅ PASSED, securityContext hint |
| **Semantic warnings** | `k8s-deployment-warnings.yaml` | Warnings + Hints sections |
| **Structural errors** | `k8s-deployment-errors.yaml` | ❌ FAILED, Errors section |
| **Optimization Hints** | `k8s-deployment-hints.yaml` | 💡 imagePullPolicy, securityContext |
| **Type auto-detect** | Any file in `examples/` | Correct type badge |
| **Import from raw URL** | GitHub raw link → "Import YAML" | YAML loaded and validated |
| **Save Template** | Valid YAML → "Save Template" | Template in sidebar |
| **Load Template** | Click template in sidebar | YAML loaded in editor |
| **Delete Template** | Click ✕ on template | Template removed |
| **Sidebar overlay** | Open sidebar, click outside | Sidebar closes |

---

## 13. Troubleshooting

### Extension does not open

- Check for errors: `chrome://extensions/` → "Errors"
- Rebuild and reload: `./build.sh` → ↺

### "Import YAML from page" does not work

- Make sure you are on a **raw** page (`raw.githubusercontent.com/...`)
- Check the background worker: `chrome://extensions/` → "Service Worker" → "Inspect"

### Streaming does not appear (text all at once)

- Verify the API key is valid (401 errors produce no text)
- Anthropic ✅, OpenAI ✅, Ollama ✅ — all require recent versions

### Copy to clipboard does not work

- The Side Panel must have active focus
- `navigator.clipboard` requires HTTPS or localhost

### Fix with AI does not show the diff

- Configure API key in Settings
- The YAML must show the purple "Needs LLM Assistance" badge
- If the LLM returns identical YAML, no diff is shown (no changes detected)

### Missing styles / broken layout

- Rebuild: `./build.sh` → reload extension

### LLM does not respond

- For Anthropic: use `claude-sonnet-4-6` or `claude-haiku-4-5-20251001`
- For Ollama: must be running at `http://localhost:11434` with a model loaded (`ollama pull llama3`)
