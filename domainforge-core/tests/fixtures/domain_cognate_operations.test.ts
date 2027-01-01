// Runs inside the generated application; copied there by domain_cognate_tests.rs.
import { afterEach, expect, test } from "bun:test";
import { allowCapabilities } from "@godspeedai/cognate-kernel-api";
import { createApp, type AppOptions } from "./generated/app.ts";
import { CAPABILITY_IDS, OPERATIONS, type Handlers } from "./generated/model.ts";
import { guarantees as scaffolded, handlers as stubs, hasRole as scaffoldedRole } from "./host.ts";

const ISSUE = "operation.issue_refund";
const CALLER = { actor: { id: "c-1", kind: "user" }, tenant: "tenant-a" } as const;
const ID = "00000000-0000-4000-8000-000000000001";
const GOOD = { refund_id: ID, amount: "50.00", reason: "late", issued_at: "2024-02-29T12:00:00Z" };
const accepted = Object.fromEntries(OPERATIONS.map((o) => [o.capability, o.guarantee]));

let app: Awaited<ReturnType<typeof createApp>> | undefined;
afterEach(async () => {
  await app?.close();
  app = undefined;
});

const calls: string[] = [];
const recording: Handlers = {
  ...stubs,
  [ISSUE]: (input) => {
    calls.push(input.amount);
    return { refund_id: input.refund_id, reason: input.reason };
  },
};

function start(overrides: Partial<AppOptions> = {}) {
  return createApp({
    store: ":memory:",
    handlers: recording,
    policy: allowCapabilities("test", CAPABILITY_IDS),
    actions: { authorize: () => ({ allow: true, reason: "test" }) },
    hasRole: (_context, role) => role === "Cashier",
    guarantees: accepted,
    ...overrides,
  });
}

async function invoke(input: unknown, overrides: Partial<AppOptions> = {}) {
  calls.length = 0;
  app = await start(overrides);
  return app.service.invoke(CALLER, { capability: ISSUE, input: input as never });
}

test("an operation within its policy succeeds", async () => {
  expect(await invoke(GOOD)).toEqual({ refund_id: ID, reason: "late" });
  expect(calls).toEqual(["50.00"]);
});

test("a precondition is compared exactly and stops the handler", async () => {
  await expect(invoke({ ...GOOD, amount: "50.000000000000000001" })).rejects.toThrow("refund_over_limit");
  expect(calls).toEqual([]);
});

test("input that breaks the contract never reaches the handler", async () => {
  for (const input of [
    { ...GOOD, amount: "0" },
    { ...GOOD, amount: 10 },
    { ...GOOD, reason: "bored" },
    { ...GOOD, refund_id: "x" },
    { ...GOOD, extra: 1 },
    { refund_id: ID, amount: "1" },
    { ...GOOD, issued_at: "2025-02-29T12:00:00Z" },
    { ...GOOD, issued_at: "2025-04-31T12:00:00+01:00" },
    { ...GOOD, issued_at: "2025-13-01T12:00:00Z" },
    { ...GOOD, issued_at: "2024-01-01T24:00:00Z" },
  ]) {
    await expect(invoke(input)).rejects.toThrow("invalid_refund");
    expect(calls).toEqual([]);
    await app!.close();
    app = undefined;
  }
});

test("a decimal beyond 28 digits or places never reaches the handler", async () => {
  for (const amount of ["0.00000000000000000000000000001", "1.0000000000000000000000000000"]) {
    await expect(invoke({ ...GOOD, amount })).rejects.toThrow("invalid_refund");
    expect(calls).toEqual([]);
    await app!.close();
    app = undefined;
  }
});

test("the declared role is required and the scaffold grants none", async () => {
  await expect(invoke(GOOD, { hasRole: scaffoldedRole })).rejects.toThrow("Cashier");
  expect(calls).toEqual([]);
});

test("the app will not start until the host accepts what it cannot enforce", async () => {
  await expect(start({ guarantees: scaffolded })).rejects.toThrow("idempotency keyed_by refund_id");
});

test("a result that breaks the contract is refused", async () => {
  await expect(
    invoke(GOOD, { handlers: { ...stubs, [ISSUE]: () => ({ refund_id: ID }) as never } }),
  ).rejects.toThrow("invalid result");
});

test("an unwritten handler fails", async () => {
  await expect(invoke(GOOD, { handlers: stubs })).rejects.toThrow("not implemented");
});
