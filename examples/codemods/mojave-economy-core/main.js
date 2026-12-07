// Mojave Economy Core (QuickJS, api = "0.3", v1.2.0)
// Framework mod exporting public pricing RPCs and publishing live market ticks.

const BASE_PRICES = {
  medkit: 60,
  canteen: 20,
  antidote: 50,
  ration: 15,
};

let marketTick = 0;
let frameCounter = 0;

function decodeAscii(bytes) {
  let out = "";
  for (let i = 0; i < bytes.length; i++) {
    out += String.fromCharCode(bytes[i]);
  }
  return out;
}

nvforever.modInterop.exportFunction(
  "quote_price",
  "item:qty -> unit_price*qty (credits)",
);
nvforever.modInterop.exportFunction(
  "apply_tax",
  "subtotal:tax_pct -> total_credits",
);

nvforever.modInterop.onInteropCall((caller, fnName, payload) => {
  const text = decodeAscii(payload);
  if (fnName === "quote_price") {
    const parts = text.split(":");
    const item = parts[0] || "medkit";
    const qty = Math.max(1, parseInt(parts[1] || "1", 10) || 1);
    const unit = BASE_PRICES[item] || 50;
    const subtotal = unit * qty;
    return String(subtotal);
  }
  if (fnName === "apply_tax") {
    const parts = text.split(":");
    const subtotal = Math.max(0, parseInt(parts[0] || "0", 10) || 0);
    const taxPct = Math.max(0, parseInt(parts[1] || "10", 10) || 0);
    const total = Math.round(subtotal * (1 + taxPct / 100));
    return String(total);
  }
  throw new Error("mojave-economy-core: unknown exported fn " + fnName);
});

globalThis.onInit = () => {
  nvforever.events.subscribe("tick");
  nvforever.log.info("mojave-economy-core v1.2.0 initialized (QuickJS)");
};

globalThis.onEvent = (kind) => {
  if (kind !== "tick") return;
  frameCounter += 1;
  if (frameCounter === 1 || frameCounter % 15 === 0) {
    marketTick += 1;
    const indexPct = 100 + ((marketTick * 3) % 15);
    nvforever.modInterop.publishTopic(
      "economy.market_tick",
      "tick=" + marketTick + ";index=" + indexPct + "%",
    );
  }
};
