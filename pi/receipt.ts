import type { ExtensionAPI, ExtensionContext } from "@earendil-works/pi-coding-agent";
import { randomUUID } from "node:crypto";
import { writeFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

type Reply = { ok: boolean; value?: { runtime: unknown; text: string } };

function bridgeModel(ctx: ExtensionContext, probe: boolean) {
  const wanted = process.env.CONNECTOID_PROBE_AGY;
  if (probe && !wanted) return;
  const models = probe ? ctx.modelRegistry.getAvailable() : [ctx.model];
  return models.find(m => m?.provider === "antigravity" && m.api === "agy-bridge" &&
    (!probe || wanted === "*" || m.id === wanted))?.id;
}

// Fabric's host program runs in this Pi under its normal policy, without a model turn.
export default function receipt(pi: ExtensionAPI) {
  pi.on("session_start", async (_event, ctx) => {
    const probe = process.env.CONNECTOID_PROBE === "1";
    const s = ctx.sessionManager;
    const name = `.connectoid-${randomUUID()}`;
    const workspace = probe ? process.env.CONNECTOID_WORKSPACE! : s.getCwd();
    const path = join(workspace, name);
    const nonce = randomUUID();
    try {
      const toolPath = pi.getAllTools().find(t => t.name === "fabric_exec")?.sourceInfo.path;
      if (!toolPath || !pi.getActiveTools().includes("fabric_exec")) return;
      writeFileSync(path, nonce, { flag: "wx", mode: 0o600 });
      let result: Reply;
      try {
        result = await new Promise<Reply>(resolve => {
          const timer = setTimeout(() => resolve({ok:false}), 15000);
          pi.events.emit("pi-fabric:program:run:v1", {
            code: `return {runtime:(await fabric.tools.call({ref:"prewalk.status",args:{}})).runtime, text:await pi.read(${JSON.stringify(path)})}`,
            reply: (reply: Reply) => { clearTimeout(timer); resolve(reply); },
          });
        });
      } finally { unlinkSync(path); }
      if (!result.ok || !result.value?.text.includes(nonce)) return;
      const agyModel = bridgeModel(ctx, probe);
      const target = new URL(probe ? "./probe.json" : "./started.json", import.meta.url);
      writeFileSync(fileURLToPath(target), JSON.stringify({
        id: s.getSessionId(), cwd: s.getCwd(), workspace, file: s.getSessionFile(), agyModel,
        pane: process.env.HC_TERMINAL_ID, toolPath, read: true, runtime: result.value.runtime,
      }), { flag: "wx", mode: 0o600 });
    } finally { if (probe) ctx.shutdown(); }
  });
}
