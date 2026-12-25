import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

// Loaded only in the newly launched Pi, beside its private one-use receipt.
export default function receipt(pi: ExtensionAPI) {
  pi.on("session_start", (_event, ctx) => {
    const s = ctx.sessionManager;
    writeFileSync(fileURLToPath(new URL("./started.json", import.meta.url)), JSON.stringify({
      id: s.getSessionId(), cwd: s.getCwd(), file: s.getSessionFile(),
      pane: process.env.HC_TERMINAL_ID, fabric: pi.getActiveTools().includes("fabric_exec"),
    }), { flag: "wx", mode: 0o600 });
  });
}
