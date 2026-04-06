// Background Service Worker — SRE DevOps Assistant
// Handles message passing between popup and content scripts.

// Open the side panel when the toolbar icon is clicked
chrome.action.onClicked.addListener((tab) => {
  chrome.sidePanel.open({ tabId: tab.id });
});

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg.type === "LlmFetch") {
    // Proxy LLM HTTP calls from the side panel (which is blocked by CORS on
    // localhost) through the background service worker (no CORS restrictions).
    const headers = new Headers(msg.headers || {});
    fetch(msg.url, { method: "POST", headers, body: msg.body })
      .then((res) => {
        if (!res.ok) {
          return res.text().then((text) => {
            sendResponse({ error: `HTTP ${res.status}: ${text}` });
          });
        }
        return res.text().then((text) => sendResponse({ text }));
      })
      .catch((err) => sendResponse({ error: err.message }));
    return true; // async response
  }

  if (msg.type === "InjectAndGetHtml") {
    // lastFocusedWindow works correctly from the side panel context;
    // currentWindow would reference the side panel's own window.
    chrome.tabs.query({ active: true, lastFocusedWindow: true }, ([tab]) => {
      if (!tab) {
        sendResponse({ error: "No active tab" });
        return;
      }
      // Primary: executeScript runs inside the tab's context — has the
      // browser's cookies, VPN routing, and authenticated sessions.
      // Fallback: direct fetch from background (public URLs only).
      chrome.scripting.executeScript({
        target: { tabId: tab.id },
        func: () => ({
          html: document.body.innerHTML,
          text: document.body.innerText,
          url: window.location.href,
          title: document.title,
        }),
      })
        .then((results) => {
          if (results && results[0]) {
            sendResponse(results[0].result);
          } else {
            sendResponse({ error: "No result from content script" });
          }
        })
        .catch((err) => {
          sendResponse({ error: err.message });
        });
    });
    return true; // indicates async response
  }
});
