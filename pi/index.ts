import type { ExtensionAPI, ExtensionContext } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { fileURLToPath } from "node:url";

const run = promisify(execFile);
const binary = process.env.CONNECTOID_BIN || fileURLToPath(new URL("../target/release/connectoid", import.meta.url));

async function status(ctx: ExtensionContext) {
  const session = ctx.sessionManager;
  const { stdout } = await run(binary, ["status", session.getSessionId(), session.getCwd()], { timeout: 12000 });
  return JSON.parse(stdout.trim());
}

export default function connectoid(pi: ExtensionAPI) {
  pi.registerCommand("connectoid", {
    description: "status: show this Pi session and Core machines",
    async handler(args, ctx) {
      if (args.trim() !== "status") return ctx.ui.notify("Usage: /connectoid status", "warning");
      ctx.ui.notify(JSON.stringify(await status(ctx)), "info");
    },
  });
  pi.registerTool({
    name: "connectoid_status",
    label: "Connectoid status",
    description: "Read the current Pi session and Herdr Core machine states. Never moves or installs anything.",
    parameters: Type.Object({}),
    async execute(_id, _params, _signal, _update, ctx) {
      const details = await status(ctx);
      return { content: [{ type: "text", text: JSON.stringify(details) }], details };
    },
  });
}
