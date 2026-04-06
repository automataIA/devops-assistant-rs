chrome.runtime.onMessage.addListener((e,n,t)=>(e.type==="GetPageHtml"&&t({html:document.body.innerHTML,url:window.location.href,title:document.title}),!0));
