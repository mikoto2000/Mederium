import { expect, test } from "@playwright/test";

async function openResidents(page) {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=resident-files&cards",
  );
  await page
    .getByRole("navigation")
    .getByRole("button", { name: "住人", exact: true })
    .click();
  const cards = page.getByRole("article");
  await expect(cards).toHaveCount(2);
  return cards;
}

async function updateSnapshot(page, update, value) {
  await page.evaluate(update, value);
  await page.evaluate(() =>
    document.dispatchEvent(new Event("visibilitychange")),
  );
}

test("resident card keyboard and pointer shortcuts preselect the exact export candidate", async ({
  page,
  baseURL,
}) => {
  const external = [];
  await page.route("**/*", (route) => {
    const origin = new URL(route.request().url()).origin;
    if (origin === baseURL) return route.continue();
    external.push(origin);
    return route.abort();
  });
  const fileChoosers = [];
  page.on("filechooser", (chooser) => fileChoosers.push(chooser));
  const cards = await openResidents(page);
  const menu = cards.nth(1).getByRole("button", { name: /その他の操作/ });
  await menu.focus();
  await page.keyboard.press("Enter");
  await expect(menu).toHaveAttribute("aria-expanded", "true");
  await page.keyboard.press("Tab");
  const shortcut = cards
    .nth(1)
    .getByRole("button", { name: "ファイルに書き出す" });
  await expect(shortcut).toBeFocused();
  await page.keyboard.press("Space");
  await expect(
    page.getByRole("heading", { name: "住人ファイルの書き出し" }),
  ).toBeFocused();
  const candidate = page.getByRole("combobox", { name: "書き出す住人" });
  await expect(candidate).toHaveValue("second-alice");
  await expect(candidate.locator("option:checked")).toContainText(
    /一覧番号 2.*アリス/,
  );
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await page.evaluate(() => {
    const fixture = window.residentCardFixture;
    const { snapshot, peerId } = fixture;
    fixture.removed = snapshot.catalog.agents.find(({ id }) => id === peerId);
    snapshot.catalog.agents = snapshot.catalog.agents.filter(
      ({ id }) => id !== peerId,
    );
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(candidate).toHaveValue("");
  await expect(
    page.getByText(/書き出す住人を選び直してください/),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "ファイルに書き出す" }),
  ).toHaveCount(0);
  await updateSnapshot(page, () => {
    const { snapshot, removed } = window.residentCardFixture;
    snapshot.catalog.agents.push(removed);
  });
  await expect(
    candidate.getByRole("option", { name: /一覧番号 2/ }),
  ).toHaveCount(1);
  await expect(candidate).toHaveValue("");
  await page
    .getByRole("navigation")
    .getByRole("button", { name: "住人", exact: true })
    .click();
  await cards
    .first()
    .getByRole("button", { name: /その他の操作/ })
    .click();
  await page.getByRole("button", { name: "ファイルに書き出す" }).click();
  await expect(candidate).not.toHaveValue("");
  await expect(candidate.locator("option:checked")).toContainText(
    /一覧番号 1.*アリス/,
  );
  expect(await page.evaluate(() => window.residentCardFixture.calls)).toEqual(
    [],
  );
  expect(fileChoosers).toEqual([]);
  expect(external).toEqual([]);
});

test("ready residents show their profile at a glance and their saved values in settings", async ({
  page,
}) => {
  const card = (await openResidents(page)).first();
  await expect(card.getByRole("heading")).toContainText("アリス");
  await expect(
    card.getByRole("img", { name: /元気.*普段どおり/ }),
  ).toBeVisible();
  await expect(card.getByText("庭に参加中")).toBeVisible();
  await expect(card.getByRole("button", { name: "場から退出" })).toBeVisible();
  for (const content of [
    "選択済み",
    "評価済み",
    "selected-fixture-model",
    "短期記憶容量",
    "長期記憶容量",
  ]) {
    await expect(
      card.getByText(content, { exact: true }).filter({ visible: true }),
    ).toHaveCount(0);
  }
  const settings = card.getByRole("button", { name: "設定を見る" });
  await settings.click();
  const dialog = page.getByRole("dialog", { name: /アリス.*の設定/ });
  for (const content of [
    /selected-fixture-model/,
    /14,000 推定トークン.*短期記憶力 4/,
    /5,000 推定トークン.*長期記憶力 2/,
    /標準値を使用/,
  ]) {
    await expect(dialog).toContainText(content);
  }
  await dialog.getByRole("button", { name: "記憶特性を再評価" }).click();
  await expect(
    page.getByRole("dialog", { name: /記憶特性を評価/ }),
  ).toContainText("本人の設定（SOUL）を外部へ1回送信");
  await page.keyboard.press("Escape");
  await expect(
    dialog.getByRole("button", { name: "記憶特性を再評価" }),
  ).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(settings).toBeFocused();
  expect(await page.evaluate(() => window.residentCardFixture.calls)).toEqual(
    [],
  );
});

test("card disclosures dismiss and existing confirmations return focus to the originating card or list", async ({
  page,
}) => {
  const cards = await openResidents(page);
  const source = cards.nth(1);
  const menu = source.getByRole("button", { name: /その他の操作/ });
  const firstMenu = cards.first().getByRole("button", { name: /その他の操作/ });
  const listHeading = page.getByRole("heading", { name: "住人", exact: true });
  await menu.click();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Escape");
  await expect(menu).toBeFocused();
  await expect(menu).toHaveAttribute("aria-expanded", "false");
  await menu.click();
  await listHeading.click();
  await expect(menu).toHaveAttribute("aria-expanded", "false");
  await menu.click();
  await firstMenu.click();
  await expect(menu).toHaveAttribute("aria-expanded", "false");

  await updateSnapshot(page, () => {
    const { snapshot } = window.residentCardFixture;
    snapshot.lifecycle = "Paused";
  });
  await expect(cards.first().getByText(/観察の停止が必要/)).toBeVisible();
  await expect(
    cards.first().getByRole("button", { name: "移動・複製" }),
  ).toBeDisabled();
  await expect(
    cards.first().getByRole("button", { name: "誤記を訂正する" }),
  ).toBeDisabled();
  await updateSnapshot(page, () => {
    const { snapshot } = window.residentCardFixture;
    snapshot.lifecycle = "Stopped";
    snapshot.busy = true;
  });
  await expect(
    cards.first().getByText("処理が終わるまでお待ちください。"),
  ).toBeVisible();
  await updateSnapshot(page, () => {
    window.residentCardFixture.snapshot.busy = false;
  });

  await menu.click();
  await source.getByRole("button", { name: "誤記を訂正する" }).click();
  const correction = page.getByRole("dialog", { name: "住人設定の誤記訂正" });
  await expect(correction).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(correction).toHaveCount(0);
  await expect(menu).toBeFocused();
  expect(await page.evaluate(() => window.residentCardFixture.calls)).toEqual(
    [],
  );
  await menu.press("Enter");
  await source.getByRole("button", { name: "誤記を訂正する" }).press("Space");
  await correction.getByLabel("訂正後の本文").fill("合成の訂正後SOUL");
  await correction.getByRole("button", { name: "差分を確認する" }).click();
  const save = correction.getByRole("button", { name: "訂正を確定する" });
  await expect(save).toBeDisabled();
  await correction.getByRole("checkbox").check();
  await save.click();
  await expect(menu).toBeFocused();

  const transfer = page.getByRole("dialog", { name: /移動・複製/ });
  await menu.click();
  await source.getByRole("button", { name: "移動・複製" }).click();
  await transfer.getByLabel("操作").selectOption("Move");
  await transfer.getByLabel("行き先").selectOption("destination-place");
  const confirm = transfer.getByRole("button", { name: /移住を確定/ });
  await updateSnapshot(page, () => {
    window.residentCardFixture.snapshot.operationContext.epoch = "1";
  });
  await expect(confirm).toBeDisabled();
  await expect(transfer.getByRole("status")).toContainText(
    "閉じてから開き直してください",
  );
  await page.keyboard.press("Escape");
  await expect(menu).toBeFocused();
  await menu.click();
  await source.getByRole("button", { name: "移動・複製" }).click();
  await transfer.getByLabel("操作").selectOption("Move");
  await transfer.getByLabel("行き先").selectOption("destination-place");
  await confirm.click();
  await expect(cards).toHaveCount(1);
  await expect(listHeading).toBeFocused();
  const [correctionCall, transferCall] = await page.evaluate(
    () => window.residentCardFixture.calls,
  );
  expect(correctionCall).toMatchObject({
    command: "correct_definition",
    args: { kind: "Soul", id: "second-alice", revision: 2 },
  });
  expect(transferCall).toMatchObject({
    command: "transfer_local_resident",
    args: {
      kind: "Move",
      source: {
        residentId: "second-alice",
        residentRevision: 3,
        scope: { worldRevision: 1, placeRevision: 1 },
      },
      operationContext: { epoch: "1" },
      destination: {
        worldId: "destination-world",
        worldRevision: 1,
        placeId: "destination-place",
        placeRevision: 1,
      },
    },
  });
  expect(
    await page.evaluate(() => window.residentCardFixture.calls.length),
  ).toBe(2);
});

test("card readiness distinguishes assessment and model problems while retaining the targeted next action", async ({
  page,
}) => {
  const cards = await openResidents(page);
  const first = cards.first();
  const second = cards.nth(1);
  await updateSnapshot(page, () => {
    const { snapshot } = window.residentCardFixture;
    Object.assign(snapshot.residents[0], {
      assessmentState: "Pending",
      canAssess: true,
      memoryAssessmentState: "Provisional",
    });
    snapshot.editingCatalog.agents[1].modelProfileId = null;
  });
  await expect(first.getByText("持続力：未評価")).toBeVisible();
  await expect(first.getByText("記憶特性：暫定容量を使用中")).toBeVisible();
  await expect(
    second.getByText(/モデル未選択/).filter({ visible: true }),
  ).toBeVisible();
  await first.getByRole("button", { name: "準備を進める" }).click();
  const stamina = page.getByRole("dialog", { name: /アリス.*の持続力を評価/ });
  await expect(stamina).toContainText(/合成接続.*selected-fixture-model/);
  await page.keyboard.press("Escape");
  await updateSnapshot(page, () => {
    const { snapshot } = window.residentCardFixture;
    Object.assign(snapshot.residents[0], {
      assessmentState: "Evaluating",
      canAssess: false,
      memoryAssessmentState: "Failed",
    });
    snapshot.editingCatalog.agents[1].modelProfileId = "missing-model";
  });
  await expect(first.getByText("持続力：評価中")).toBeVisible();
  await expect(
    first.getByText("記憶特性：今回の評価を確定できませんでした"),
  ).toBeVisible();
  await expect(
    second.getByText(/登録済みのモデルを利用できません/),
  ).toBeVisible();
  await first.getByRole("button", { name: "記憶特性を再評価" }).click();
  const memory = page.getByRole("dialog", { name: /アリス.*の記憶特性を評価/ });
  await expect(memory).toContainText(/API利用料金/);
  await updateSnapshot(page, () => {
    window.residentCardFixture.snapshot.residents[0].memoryAssessmentRevision =
      "changed";
  });
  await expect(memory.getByRole("alert")).toContainText(
    "評価の条件が変わりました",
  );
  await expect(
    memory.getByRole("button", { name: "送信先を確認して評価する" }),
  ).toBeDisabled();
  await page.keyboard.press("Escape");
  await updateSnapshot(page, () => {
    const { snapshot } = window.residentCardFixture;
    Object.assign(snapshot.residents[0], {
      memoryAssessmentState: "ReviewRequired",
      memoryUnknownExecutionId: "held-resident-execution",
    });
  });
  await expect(first.getByText("記憶特性：利用実績の確認が必要")).toBeVisible();
  await expect(
    first.getByRole("button", { name: "記憶特性評価の復旧へ" }),
  ).toBeVisible();
  await first.getByRole("button", { name: "記憶特性を再評価" }).click();
  await expect(memory).toContainText(
    "前回の利用実績は未確定のまま保持します。",
  );
  await page.keyboard.press("Escape");
  await updateSnapshot(page, () => {
    const { snapshot } = window.residentCardFixture;
    Object.assign(snapshot.residents[0], {
      assessmentState: "Assessed",
      memoryAssessmentState: "SettlementRequired",
    });
  });
  await expect(first.getByText("記憶特性：精算待ち")).toBeVisible();
  await expect(
    first.getByRole("button", { name: "記憶特性を再評価" }),
  ).toHaveCount(0);
  await first.getByRole("button", { name: "記憶特性評価の精算へ" }).click();
  await expect(
    page.getByRole("region", { name: "復旧", exact: true }),
  ).toBeVisible();
  expect(await page.evaluate(() => window.residentCardFixture.calls)).toEqual(
    [],
  );
});

test("only the selected namesake joins or leaves the currently selected place", async ({
  page,
}) => {
  const cards = await openResidents(page);
  const first = cards.first();
  const second = cards.nth(1);
  await expect(second.getByText("招待待ち")).toBeVisible();
  await second.getByRole("button", { name: "場に招く" }).click();
  await expect(second.getByText("庭に参加中")).toBeVisible();
  await second.getByRole("button", { name: "場から退出" }).click();
  await expect(second.getByText("招待待ち")).toBeVisible();
  await expect(first.getByText("庭に参加中")).toBeVisible();
  const calls = await page.evaluate(() => window.residentCardFixture.calls);
  expect(
    calls.map(({ command, args }) => [
      command,
      args.value.value.agentId,
      args.value.value.present,
    ]),
  ).toEqual([
    ["apply_change", "second-alice", true],
    ["apply_change", "second-alice", false],
  ]);
});

test("namesakes in another place show only their own confirmed attendance", async ({
  page,
  baseURL,
}) => {
  const external = [];
  await page.route("**/*", (route) => {
    const origin = new URL(route.request().url()).origin;
    if (origin === baseURL) return route.continue();
    external.push(origin);
    return route.abort();
  });
  const cards = await openResidents(page);
  await updateSnapshot(page, () => {
    const { snapshot } = window.residentCardFixture;
    const [first, second] = snapshot.catalog.agents;
    snapshot.observationWorlds[0].places.push({
      id: "greenhouse",
      name: "温室",
      revision: 1,
      participants: [{ id: first.id, name: first.name }],
    });
    snapshot.observationWorlds[1].places[0].participants = [
      { id: second.id, name: second.name },
    ];
    for (const resident of snapshot.residents) resident.placeId = "greenhouse";
    snapshot.memberships = [];
    snapshot.editingMemberships = [
      { agentId: second.id, present: true, revision: 1 },
    ];
  });
  await expect(cards.first().locator(".resident-participation")).toHaveText(
    "配置先：温室（参加中）",
  );
  await expect(cards.nth(1).locator(".resident-participation")).toHaveText(
    "配置先：温室（未参加）",
  );
  await expect(
    cards.first().getByRole("button", { name: "場に招く" }),
  ).toBeDisabled();
  await expect(
    cards.nth(1).getByRole("button", { name: "場から退出" }),
  ).toBeDisabled();
  await updateSnapshot(page, () => {
    const { snapshot } = window.residentCardFixture;
    const { id, name } = snapshot.catalog.agents[1];
    snapshot.observationWorlds[0].places.find(
      (place) => place.id === "greenhouse",
    ).participants = [{ id, name }];
  });
  await expect(cards.first().locator(".resident-participation")).toHaveText(
    "配置先：温室（未参加）",
  );
  await expect(cards.nth(1).locator(".resident-participation")).toHaveText(
    "配置先：温室（参加中）",
  );
  expect(await page.evaluate(() => window.residentCardFixture.calls)).toEqual(
    [],
  );
  expect(external).toEqual([]);
});

test("long names and expanded card actions stay readable as width and zoom change", async ({
  page,
}) => {
  await openResidents(page);
  await updateSnapshot(page, () => {
    const { snapshot } = window.residentCardFixture;
    const agent = snapshot.catalog.agents[0];
    for (let index = 2; index < 24; index++) {
      snapshot.catalog.agents.push({
        ...agent,
        id: "card-" + index,
        name: "試".repeat(98) + index,
      });
    }
  });
  const cards = page.getByRole("article");
  await expect(cards).toHaveCount(24);
  const card = cards.last();
  const heading = card.getByRole("heading");
  const menu = card.getByRole("button", { name: /その他の操作/ });
  const name = heading.locator(":scope > span").last();
  for (const [width, zoom] of [
    [1182, 1],
    [860, 1.5],
    [500, 2],
    [320, 1],
    [320, 1.5],
    [320, 2],
  ]) {
    await page.setViewportSize({ width, height: 780 });
    await page.evaluate((value) => {
      document.body.style.zoom = String(value);
    }, zoom);
    const metrics = await name.evaluate((node) => {
      const nameRange = document.createRange();
      nameRange.selectNodeContents(node);
      const rows = nameRange.getClientRects().length;
      nameRange.setEnd(node.firstChild, 1);
      const glyph = nameRange.getBoundingClientRect().width;
      return { ...node.getBoundingClientRect().toJSON(), rows, glyph };
    });
    const description = `${width}px at ${zoom * 100}%`;
    expect
      .soft(metrics.width, description)
      .toBeGreaterThanOrEqual(metrics.glyph * 2);
    expect.soft(metrics.rows, description).toBeLessThan(100);
    await menu.focus();
    await page.keyboard.press("Space");
    const exportButton = card.getByRole("button", {
      name: "ファイルに書き出す",
    });
    await expect(exportButton).toBeVisible();
    await page.keyboard.press("Tab");
    await expect(exportButton).toBeFocused();
    const action = await exportButton.boundingBox();
    const frame = await card.boundingBox();
    const title = await heading.boundingBox();
    const toggle = await menu.boundingBox();
    expect(
      title.x + title.width <= toggle.x + 1 ||
        title.y + title.height <= toggle.y + 1,
    ).toBe(true);
    expect(action.x).toBeGreaterThanOrEqual(frame.x);
    expect(action.x + action.width).toBeLessThanOrEqual(frame.x + frame.width);
    expect(action.y + action.height).toBeLessThanOrEqual(
      frame.y + frame.height,
    );
    expect(frame.x + frame.width).toBeLessThanOrEqual(width);
    await page.keyboard.press("Escape");
    await expect(menu).toBeFocused();
  }
});
