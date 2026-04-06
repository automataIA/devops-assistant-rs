// Content Script Bridge — SRE DevOps Assistant
// Injected into pages to extract DOM content on request.

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg.type === "GetPageHtml") {
    sendResponse({
      html: document.body.innerHTML,
      url: window.location.href,
      title: document.title,
    });
  }
  return true;
});
