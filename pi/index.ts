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

async function move(ctx: ExtensionContext, machine: string, parent: string) {
  if (!ctx.hasUI) throw new Error("A move requires interactive confirmation in Pi.");
  if (!/^[a-zA-Z0-9][a-zA-Z0-9_.-]*$/.test(machine) || !parent.startsWith("/") || /[\x00-\x1f\x7f]/.test(parent)) {
    throw new Error("Specify a Core machine and an absolute workspace parent.");
  }
  const current = await status(ctx);
  const { id, cwd, pane } = current.session;
  const file = ctx.sessionManager.getSessionFile();
  const root = process.env.PI_FABRIC_ROOT;
  if (!file || current.binding !== "labelled" || current.profile || !root) {
    throw new Error("Move requires a saved, labelled, default-profile Pi and PI_FABRIC_ROOT.");
  }
  const model = ctx.model;
  const selected = model?.provider === "antigravity" ? model.id : undefined;
  const requireAgy = selected !== undefined || process.env.CONNECTOID_REQUIRE_AGY !== undefined;
  const check = JSON.parse((await run(binary, ["check", machine], {
    env: requireAgy ? { ...process.env, CONNECTOID_REQUIRE_AGY: "1" } : process.env,
  })).stdout);
  if (check.state !== "disk_match" && check.state !== "update_needed") return check;
  if (!check.machine_id || !/^[a-f0-9]{64}$/.test(check.build)) throw new Error("Missing machine or Fabric identity");
  const action = check.state === "update_needed" ? "Install and verify" : "Verify (install if needed)";
  const providerCheck = requireAgy ? `\nVerify Antigravity${selected ? ` model ${selected}` : ""}, CLI sign-in and ACP startup. No model prompt.` : "";
  const message = `Move ${id} (${pane}) from ${cwd} to a new directory under ${machine}:${parent}?\n${action} Fabric ${check.build} on ${machine} only. No Pi or dependency installs.${providerCheck}\nThis copies Git history, Git-visible files and this conversation. The source closes after verification. Use only a trusted, credential-free project.`;
  if (!await ctx.ui.confirm("Move this Pi session?", message)) return { state: "declined" };
  if (ctx.sessionManager.getSessionId() !== id || ctx.sessionManager.getSessionFile() !== file) throw new Error("Session changed");
  if (ctx.model?.provider !== model?.provider || ctx.model?.id !== model?.id) throw new Error("Model changed. Confirm the move again.");
  // The mover must survive closing this Pi. A Core dispatch is not completion.
  const env = [`HC_TERMINAL_ID=${pane}`, `CONNECTOID_PI_PID=${process.pid}`, `PI_FABRIC_ROOT=${root}`];
  if (process.env.PI_CODING_AGENT_DIR) env.push(`PI_CODING_AGENT_DIR=${process.env.PI_CODING_AGENT_DIR}`);
  if (requireAgy) env.push("CONNECTOID_REQUIRE_AGY=1");
  if (selected) env.push(`CONNECTOID_AGY_MODEL=${selected}`);
  const { stdout } = await run("hc", ["run", "--bg", "--json", "--no-parent", "--no-notify", "--rm", "--cwd", cwd,
    "--", "env", ...env, binary, "move", id, cwd, file, machine, parent, "--confirm", check.machine_id, check.build]);
  return { state: "submitted", mover: JSON.parse(stdout).address, id };
}

export default function connectoid(pi: ExtensionAPI) {
  let pending: string | undefined;
  async function requestMove(ctx: ExtensionContext, machine: string, parent: string) {
    const outcome = await move(ctx, machine, parent);
    if (outcome.state === "submitted") pending = outcome.id;
    return outcome;
  }
  async function cancelPending() {
    if (pending) await run(binary, ["cancel", pending]).catch(() => {}); // too late after close
  }
  pi.on("session_shutdown", cancelPending);
  pi.on("model_select", async ({model, previousModel}) => {
    if (model.provider === previousModel?.provider && model.id === previousModel.id) return;
    if (model.provider === "antigravity" || previousModel?.provider === "antigravity") await cancelPending();
  });
  pi.registerCommand("connectoid", {
    description: "status | move MACHINE /workspace/parent | progress | cancel",
    async handler(args, ctx) {
      const command = args.trim();
      const request = /^move\s+(\S+)\s+(.+)$/.exec(command);
      const id = ctx.sessionManager.getSessionId();
      if (command === "status") ctx.ui.notify(JSON.stringify(await status(ctx)), "info");
      else if (request) ctx.ui.notify(JSON.stringify(await requestMove(ctx, request[1], request[2])), "info");
      else if (command === "progress" || command === "cancel") {
        const { stdout } = await run(binary, [command, id]);
        ctx.ui.notify(command === "cancel" ? "Cancelled" : JSON.parse(stdout) ?? "No move", "info");
      } else ctx.ui.notify("Usage: /connectoid status | move MACHINE /workspace/parent | progress | cancel", "warning");
    },
  });
  pi.registerTool({
    name: "connectoid_move",
    label: "Request Pi handoff",
    description: "Ask the user to confirm moving this saved Pi session to a new workspace. Submitted does not mean resumed.",
    parameters: Type.Object({ machine: Type.String(), parent: Type.String() }),
    async execute(_id, { machine, parent }, _signal, _update, ctx) {
      const details = await requestMove(ctx, machine, parent);
      return { content: [{ type: "text", text: JSON.stringify(details) }], details };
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
