// ========== JS Bridge for Chrome Extension APIs ==========
// These functions are called from Rust/WASM via wasm_bindgen
// Only Chrome Storage and messaging remain - IndexedDB is now pure Rust via rexie

// --- LLM proxy via background service worker ---
// Routes fetch through the background to bypass CORS restrictions on
// localhost (Ollama) when called from a chrome-extension:// origin.
async function llm_fetch_via_background(url, headers_json, body) {
  return new Promise((resolve, reject) => {
    chrome.runtime.sendMessage(
      { type: "LlmFetch", url, headers: JSON.parse(headers_json), body },
      (response) => {
        if (chrome.runtime.lastError) {
          reject(chrome.runtime.lastError.message);
        } else if (response.error) {
          reject(response.error);
        } else {
          resolve(response.text);
        }
      }
    );
  });
}

// --- Chrome Storage ---
async function chrome_storage_get(key) {
  return new Promise((resolve) => {
    if (typeof chrome !== 'undefined' && chrome.storage) {
      chrome.storage.local.get(key, (result) => {
        resolve(JSON.stringify(result[key] || null));
      });
    } else {
      const val = localStorage.getItem(key);
      resolve(val || JSON.stringify(null));
    }
  });
}

async function chrome_storage_set(key, value_json) {
  return new Promise((resolve) => {
    if (typeof chrome !== 'undefined' && chrome.storage) {
      const obj = {};
      obj[key] = JSON.parse(value_json);
      chrome.storage.local.set(obj, () => resolve());
    } else {
      localStorage.setItem(key, value_json);
      resolve();
    }
  });
}

// --- Clipboard ---
async function write_to_clipboard(text) {
  await navigator.clipboard.writeText(text);
}

// --- Page Extraction (Chrome extension only) ---
async function get_page_html() {
  return new Promise((resolve, reject) => {
    if (typeof chrome !== 'undefined' && chrome.runtime) {
      chrome.runtime.sendMessage({ type: "InjectAndGetHtml" }, (response) => {
        if (chrome.runtime.lastError) {
          reject(chrome.runtime.lastError.message);
        } else {
          resolve(JSON.stringify(response));
        }
      });
    } else {
      reject("Not running as Chrome extension");
    }
  });
}
