import init, * as bindings from '/sre-agents-popup.js';
const wasm = await init({ module_or_path: '/sre-agents-popup_bg.wasm' });


window.wasmBindings = bindings;


dispatchEvent(new CustomEvent("TrunkApplicationStarted", {detail: {wasm}}));
