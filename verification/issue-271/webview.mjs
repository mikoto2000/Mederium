import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout } from "node:timers/promises";
import { chromium, expect } from "@playwright/test";

const binary = resolve(process.argv[2]);
const variant = process.argv[3];
assert(["short", "long", "recovery"].includes(variant));
const scratch = mkdtempSync(join(tmpdir(), "md271-"));
writeFileSync(join(scratch, "synthetic-fixture"), "");
console.log(`Isolated ${variant} fixture at ${scratch}`);
const portServer = createServer();
await new Promise((ready) => portServer.listen(0, "127.0.0.1", ready));
const { port } = portServer.address();
await new Promise((closed) => portServer.close(closed));
const endpoint = "http://127.0.0.1:" + port;

const read = (path) => JSON.parse(readFileSync(path, "utf8"));
async function until(readValue, label) {
  const deadline = Date.now() + 45_000;
  while (Date.now() < deadline) {
    const value = await readValue();
    if (value) return value;
    await setTimeout(100);
  }
  throw new Error("Timed out waiting for " + label);
}

let processUnderTest;
let browser;
async function launch(crashStage) {
  const env = {
    ...process.env,
    MEDERIUM_COMPARISON_WEBVIEW_FIXTURE: scratch,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
      "--remote-debugging-port=" +
      port +
      " --disable-background-networking --no-first-run",
    WEBVIEW2_USER_DATA_FOLDER: join(scratch, "webview"),
  };
  delete env.RUST_MIN_STACK;
  delete env.MEDERIUM_COMPARISON_CRASH_FIXTURE;
  delete env.MEDERIUM_COMPARISON_CRASH_STAGE;
  if (crashStage) {
    env.MEDERIUM_COMPARISON_CRASH_FIXTURE = scratch;
    env.MEDERIUM_COMPARISON_CRASH_STAGE = crashStage;
  }
  processUnderTest = spawn(
    binary,
    ["comparison_webview_fixture", "--ignored", "--nocapture"],
    {
      env,
      stdio: "inherit",
      windowsHide: true,
    },
  );
  await until(async () => {
    assert.equal(processUnderTest.exitCode, null, "WebView fixture exited");
    try {
      return (await fetch(endpoint + "/json/version")).ok;
    } catch {
      return false;
    }
  }, "isolated WebView2 debugger");
  browser = await chromium.connectOverCDP(endpoint);
  const page = await until(
    () =>
      browser
        .contexts()[0]
        ?.pages()
        .find((p) => p.url().includes("tauri.localhost")),
    "product page",
  );
  page.setDefaultTimeout(15_000);
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  await page.getByRole("button", { name: "設定済みの箱庭で評価" }).click();
  return page;
}

async function stop() {
  if (
    processUnderTest?.exitCode === null &&
    processUnderTest.signalCode === null
  ) {
    const exited = new Promise((done) => processUnderTest.once("exit", done));
    processUnderTest.kill();
    await exited;
  }
  if (browser?.isConnected()) await browser.close();
  await until(async () => {
    try {
      await fetch(endpoint + "/json/version");
      return false;
    } catch {
      return true;
    }
  }, "closed isolated WebView2 debugger");
}

const evaluations = join(scratch, "local-evaluation");
const longSoul = "あ".repeat(12_376) + "x😀e\u0301\r\n\r\\  ";
async function start(page) {
  const panel = page.locator("#selected-evaluation-content");
  await panel.getByLabel("評価方法").selectOption("comparison");
  for (const condition of ["A", "B"]) {
    await panel.getByText("条件 " + condition + " の世界と場").click();
    await panel.getByLabel(condition + " WORLD の名前").fill("合成世界");
    await panel
      .getByLabel(condition + " WORLD の本文")
      .fill(variant === "long" ? "w".repeat(49_000) : "SHARED-WORLD");
    await panel.getByLabel(condition + " PLACE の名前").fill("場 " + condition);
    await panel
      .getByLabel(condition + " PLACE の本文")
      .fill("ONLY-PLACE-" + condition);
  }
  await panel.getByText("共通の3住人", { exact: true }).click();
  for (let i = 1; i <= 3; i++) {
    await panel.getByLabel("住人 " + i + " SOUL の名前").fill("Resident " + i);
    const body = panel.getByLabel("住人 " + i + " SOUL の本文");
    if (variant === "long" && i === 1) {
      await body.evaluate((field, content) => {
        const clipboardData = new DataTransfer();
        clipboardData.setData("text/plain", content);
        field.dispatchEvent(
          new ClipboardEvent("paste", {
            bubbles: true,
            cancelable: true,
            clipboardData,
          }),
        );
      }, longSoul);
    } else {
      await body.fill("SOUL-ONLY-" + i);
    }
  }
  await panel.getByLabel("比較で使う共通モデル").selectOption({ index: 1 });
  await panel.getByRole("button", { name: "比較条件を確認" }).click();
  await expect(panel.getByText("A1 → B1 · 各2ターン")).toBeVisible();
  await panel.getByRole("checkbox", { name: /非課金|課金されない/ }).check();
  await panel.getByRole("button", { name: "この条件で比較評価を開始" }).click();
  return until(() => {
    if (!existsSync(evaluations)) return;
    return readdirSync(evaluations)
      .map((id) => join(evaluations, id))
      .find((path) => existsSync(join(path, "comparison-started.json")));
  }, "comparison start");
}

const comparisonResult = (directory, state) =>
  until(() => {
    return readdirSync(directory)
      .filter((name) => /^comparison-result(?:-g\d+)?\.json$/.test(name))
      .map((name) => read(join(directory, name)))
      .find((value) => value.result.state === state);
  }, state + " comparison result");

const reader = (module, path) =>
  JSON.parse(
    execFileSync("python", ["-B", "-m", "scripts.evaluation." + module, path], {
      encoding: "utf8",
    }),
  );

function queryLedger(trial, query, parameters = []) {
  const program = `
import json, pathlib, sqlite3, sys
with sqlite3.connect(pathlib.Path(sys.argv[1]).as_uri() + '?mode=ro', uri=True) as db:
    print(json.dumps(db.execute(sys.argv[2], json.loads(sys.argv[3])).fetchone()))
`;
  return JSON.parse(
    execFileSync(
      "python",
      [
        "-B",
        "-c",
        program,
        join(evaluations, trial, "generation-2", "mederium.db"),
        query,
        JSON.stringify(parameters),
      ],
      { encoding: "utf8" },
    ),
  );
}

try {
  const page = await launch(variant === "recovery" ? "reserved" : undefined);
  const directory = await start(page);
  const header = read(join(directory, "comparison-started.json"));
  const ids = header.trials.map(({ trialId }) => trialId);
  let oldExecution;
  if (variant === "recovery") {
    const marker = join(scratch, "execution-ready");
    oldExecution = await until(
      () => existsSync(marker) && readFileSync(marker, "utf8"),
      "durable pre-intake reservation",
    );
    await stop();
    assert.deepEqual(
      queryLedger(
        ids[0],
        `SELECT
      (SELECT count(*) FROM resource_executions WHERE id=?),
      (SELECT count(*) FROM selected_evaluation_intake),
      (SELECT count(*) FROM resource_send_intents),
      (SELECT count(*) FROM resource_dispatch_claims),
      (SELECT count(*) FROM resource_communication_facts),
      (SELECT count(*) FROM resource_usage_facts),
      (SELECT count(*) FROM simulation_turns)`,
        [oldExecution],
      ),
      [1, 0, 0, 0, 0, 0, 0],
    );
    const restarted = await launch();
    await restarted
      .getByRole("button", { name: "保存済みの評価を見る" })
      .click();
    const check = restarted.getByRole("button", {
      name: "再開条件を確認 " + header.comparisonId,
    });
    await check.click();
    await restarted.getByRole("button", { name: "保存結果を確定" }).click();
    const partial = await comparisonResult(directory, "interrupted");
    assert.equal(partial.result.trials[0].normalTurns, 0);
    assert.equal(partial.result.trials[1].state, "unstarted");
    assert(!existsSync(join(directory, "trial-2-intent.json")));
    assert(!existsSync(join(evaluations, ids[1])));
    const saved = reader("comparison_result", directory);
    assert.equal(saved.public[0].report.result.usage.requests, 0);
    assert.equal(saved.public[0].report.result.completion.missing, 2);
    assert.deepEqual(
      queryLedger(
        ids[0],
        `SELECT
       (SELECT count(*) FROM resource_unsent_receipts WHERE execution_id=?1 AND released=0),
       (SELECT count(*) FROM stamina_completions WHERE execution_id=?1 AND successful=0),
       (SELECT count(*) FROM resource_account_versions WHERE execution_id=?1)`,
        [oldExecution],
      ),
      [1, 1, 0],
    );
    await check.click();
    const resume = restarted.getByRole("button", { name: "この試行を再開" });
    await expect(resume).toBeDisabled();
    await restarted.getByRole("checkbox", { name: /非課金/ }).check();
    await resume.click();
  }
  const end = await comparisonResult(directory, "completed");
  assert.equal(end.comparisonId, header.comparisonId);
  assert.deepEqual(
    end.result.trials.map(({ trialId, normalTurns }) => [trialId, normalTurns]),
    ids.map((id) => [id, 2]),
  );
  const report = reader("comparison_result", directory);
  for (const [index, item] of report.public.entries()) {
    assert.equal(item.report.result.completion.missing, 0);
    assert.equal(
      item.report.result.retryEvidence.admittedByPurpose.Stamina.primary,
      3,
    );
    assert.equal(
      item.report.result.retryEvidence.admittedByPurpose.MemoryTraits.primary,
      3,
    );
    assert.deepEqual(
      queryLedger(
        ids[index],
        `SELECT
      (SELECT count(*) FROM resident_assessments),
      (SELECT count(*) FROM resident_memory_traits WHERE origin='Assessed'),
      (SELECT count(*) FROM memberships WHERE present),
      (SELECT count(*) FROM simulation_turns WHERE outcome IN ('spoken','silent'))`,
      ),
      [3, 3, 3, 2],
    );
  }
  if (oldExecution) {
    assert.deepEqual(
      queryLedger(
        ids[0],
        `SELECT count(*) FROM stamina_attempts a
      JOIN selected_evaluation_intake i USING(execution_id)
      WHERE a.execution_id<>? AND i.segment=2 AND i.primary_request=1`,
        [oldExecution],
      ),
      [3],
    );
  }
  if (variant === "long") {
    assert.equal(header.plan.definition.residents[0].soul.markdown, longSoul);
    assert(
      readFileSync(join(directory, "comparison-started.json")).length >
        128 * 1024,
    );
  }
  console.log(
    JSON.stringify({
      variant,
      root: scratch,
      comparisonId: header.comparisonId,
      trialIds: ids,
      startedBytes: readFileSync(join(directory, "comparison-started.json"))
        .length,
      firstSoulBytes: Buffer.byteLength(
        header.plan.definition.residents[0].soul.markdown,
      ),
      oldExecution,
      normal: [2, 2],
      missing: [0, 0],
    }),
  );
} finally {
  await stop();
}
