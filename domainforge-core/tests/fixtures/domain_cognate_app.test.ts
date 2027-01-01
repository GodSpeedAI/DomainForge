// Runs inside the generated application; copied there by domain_cognate_tests.rs.
import { afterEach, expect, test } from "bun:test";
import { createClient } from "@godspeedai/cognate-client";
import { allowCapabilities, denyAll } from "@godspeedai/cognate-kernel-api";
import { createApp } from "./generated/app.ts";
import { CAPABILITY_IDS, type Handlers } from "./generated/model.ts";
import { actions as hostActions, handlers as stubs } from "./host.ts";

const ISSUE = "flow.money.order.customer";
const CALLER = { actor: { id: "agent-1", kind: "user" }, tenant: "tenant-a" } as const;

let app: Awaited<ReturnType<typeof createApp>> | undefined;
afterEach(async () => {
  await app?.close();
  app = undefined;
});

async function start(handlers: Handlers, options: { allow: boolean } = { allow: true }) {
  app = await createApp({
    store: ":memory:",
    handlers,
    policy: options.allow ? allowCapabilities("test", CAPABILITY_IDS) : denyAll,
    actions: options.allow ? { authorize: () => ({ allow: true, reason: "test" }) } : hostActions,
  });
  return createClient({ service: app.service, caller: CALLER });
}

function recording() {
  const issued: number[] = [];
  const handlers: Handlers = {
    ...stubs,
    "entity.order.lookup": (key) => ({ id: key }),
    [ISSUE]: (request) => {
      issued.push(request.quantity);
      return { issued: true };
    },
  };
  return { issued, handlers };
}

async function run(client: Awaited<ReturnType<typeof start>>, quantity: number, unit = "USD") {
  const { runId } = await client.startRun(
    `agent.${ISSUE}`,
    { quantity, unit, from: "o-1", to: "c-1" },
    { idempotencyKey: crypto.randomUUID() },
  );
  for (let i = 0; i < 800; i++) {
    const view = await client.run(runId).get();
    if (["completed", "failed"].includes(view.status) || view.openContinuations.length > 0) return view;
    await Bun.sleep(10);
  }
  throw new Error("run did not settle");
}

test("lookup runs with no model provider", async () => {
  await start(recording().handlers);
  const found = await app!.service.invoke(CALLER, { capability: "entity.order.lookup", input: { key: "o-1" } });
  expect(found).toEqual({ id: "o-1" });
});

test("40 is issued without approval and recorded in the read model", async () => {
  const { issued, handlers } = recording();
  const client = await start(handlers);
  const view = await run(client, 40);
  expect(view.status).toBe("completed");
  expect(view.output).toMatchObject({ status: "completed" });
  expect(issued).toEqual([40]);
  const events: string[] = [];
  for await (const event of app!.service.events(CALLER, { runId: view.runId, follow: false })) events.push(event.eventType);
  expect(events).toContain(`${ISSUE}.requested`);
  expect(events).toContain(`${ISSUE}.completed`);
  let read = "";
  for (let i = 0; i < 300 && !read.includes(view.runId); i++) {
    read = JSON.stringify(await app!.service.readProjection(CALLER, { name: "flows" }));
    await Bun.sleep(10);
  }
  expect(read).toContain(view.runId);
});

test("60 is not issued until approved", async () => {
  const { issued, handlers } = recording();
  const client = await start(handlers);
  const waiting = await run(client, 60);
  expect(waiting.openContinuations).toHaveLength(1);
  expect(waiting.openContinuations[0]!.type).toBe("flow-approval");
  expect(issued).toEqual([]);
  await client.resolveContinuation(waiting.openContinuations[0]!.id, "resume", { approved: true });
  await app!.idle();
  expect((await client.run(waiting.runId).get()).status).toBe("completed");
  expect(issued).toEqual([60]);
});

test("a denial and a malformed decision issue nothing", async () => {
  const { issued, handlers } = recording();
  const client = await start(handlers);
  for (const decision of [{ approved: false }, { approved: "yes" }]) {
    const waiting = await run(client, 60);
    await client.resolveContinuation(waiting.openContinuations[0]!.id, "resume", decision);
    await app!.idle();
    expect((await client.run(waiting.runId).get()).output).toMatchObject({ status: "denied" });
  }
  expect(issued).toEqual([]);
});

test("invoking the flow capability directly cannot skip the approval", async () => {
  const { issued, handlers } = recording();
  await start(handlers);
  for (const quantity of [40, 60]) {
    await expect(
      app!.service.invoke(CALLER, { capability: ISSUE, input: { quantity, unit: "USD", from: "o-1", to: "c-1" } }),
    ).rejects.toThrow();
  }
  expect(issued).toEqual([]);
});

test("other units and non-positive amounts are rejected", async () => {
  const { issued, handlers } = recording();
  const client = await start(handlers);
  expect((await run(client, 40, "EUR")).output).toMatchObject({ status: "rejected" });
  expect((await run(client, -1)).output).toMatchObject({ status: "rejected" });
  expect(issued).toEqual([]);
});

test("an unwritten handler fails the run", async () => {
  const client = await start(stubs);
  expect((await run(client, 40)).status).toBe("failed");
});

test("the scaffolded host authorizes nothing", async () => {
  const client = await start(recording().handlers, { allow: false });
  await expect(run(client, 40)).rejects.toThrow();
});
