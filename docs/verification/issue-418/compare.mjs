import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { join, resolve } from "node:path";
import { chromium } from "playwright";
import { availability, markup, scenes } from "./fixtures.mjs";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const baseline = "2ba92a510ee9ebaadc1630356ac460994e47a04c";
const reviewed = "6291e46ce5252e9f0a708ba247978af0baf157cc";
const phase = process.argv[2];
assert.ok(
  ["red", "review-red", "compare"].includes(phase),
  "Specify red, review-red or compare",
);
const output = resolve(
  process.argv[3] ?? join(root, "docs/verification/issue-418/evidence"),
);
await mkdir(output, { recursive: true });

async function stylesheet(file, revision) {
  const path = `ui/src/${file}`;
  const css = revision
    ? execFileSync("git", ["show", `${revision}:${path}`], {
        cwd: root,
        encoding: "utf8",
      })
    : await readFile(join(root, path), "utf8");
  const imports = [...css.matchAll(/^@import "\.\/(.+)";$/gm)];
  const dependencies = await Promise.all(
    imports.map(([, name]) => stylesheet(name, revision)),
  );
  return dependencies.join("\n") + css.replace(/^@import ".+";$/gm, "");
}

function contrast(first, second) {
  const luminance = (color) => {
    assert.match(color, /^rgb\(\d+, \d+, \d+\)$/);
    const [red, green, blue] = color.match(/\d+/g).map((value) => {
      const channel = Number(value) / 255;
      return channel <= 0.04045
        ? channel / 12.92
        : ((channel + 0.055) / 1.055) ** 2.4;
    });
    return red * 0.2126 + green * 0.7152 + blue * 0.0722;
  };
  const colors = [luminance(first), luminance(second)].sort((a, b) => b - a);
  return (colors[0] + 0.05) / (colors[1] + 0.05);
}

const check = (page, name) => page.locator(`[data-check="${name}"]`);
async function readStyle(locator) {
  return locator.evaluate((element) => {
    function surface(node) {
      const color = getComputedStyle(node).backgroundColor;
      return color.endsWith(", 0)") ? surface(node.parentElement) : color;
    }
    const style = getComputedStyle(element);
    const rect = element.getBoundingClientRect();
    const extent = Math.max(
      0,
      parseFloat(style.outlineWidth) + parseFloat(style.outlineOffset),
    );
    let top = 0;
    let bottom = document.documentElement.clientHeight;
    let left = 0;
    let right = document.documentElement.clientWidth;
    for (
      let parent = element.parentElement;
      parent && parent !== document.body;
      parent = parent.parentElement
    ) {
      const parentStyle = getComputedStyle(parent);
      const parentBox = parent.getBoundingClientRect();
      if (parentStyle.overflowY !== "visible") {
        top = Math.max(top, parentBox.top + parent.clientTop);
        bottom = Math.min(
          bottom,
          parentBox.top + parent.clientTop + parent.clientHeight,
        );
      }
      if (parentStyle.overflowX !== "visible") {
        left = Math.max(left, parentBox.left + parent.clientLeft);
        right = Math.min(
          right,
          parentBox.left + parent.clientLeft + parent.clientWidth,
        );
      }
    }
    const stickyNavigation = document.querySelector(".primary-navigation");
    if (
      !stickyNavigation.contains(element) &&
      !element.closest("dialog:modal")
    ) {
      top = Math.max(top, stickyNavigation.getBoundingClientRect().bottom);
    }
    return {
      ink: style.color,
      surface: surface(element),
      outside: surface(element.parentElement),
      border: style.borderTopColor,
      borderStyle: style.borderTopStyle,
      outline: style.outlineColor,
      outlineStyle: style.outlineStyle,
      outlineWidth: style.outlineWidth,
      outlineFits:
        rect.left - extent >= left &&
        rect.right + extent <= right &&
        rect.top - extent >= top &&
        rect.bottom + extent <= bottom,
      underline: style.textDecorationLine.includes("underline"),
      opacity: Number(style.opacity),
      shadow: style.boxShadow,
      accent: style.accentColor,
    };
  });
}

const controls = {
  observation: {
    nav: "nav-current",
    primary: "primary",
    quiet: "quiet",
    envelope: "envelope",
  },
  garden: { selected: "garden-current" },
  settings: {
    selected: "settings-current",
    input: "text-input",
    invalid: "invalid-input",
    select: "select",
  },
  companion: { selectedPlace: "companion-place", selectedTab: "companion-tab" },
};

const viewports = [
  { name: "desktop", width: 1182, height: 832, zoom: 100 },
  { name: "narrow", width: 320, height: 832, zoom: 100 },
  { name: "text-200", width: 1182, height: 832, zoom: 200 },
];

const browser = await chromium.launch({
  channel: "msedge",
  args: [
    "--disable-background-networking",
    "--host-resolver-rules=MAP * ~NOTFOUND",
  ],
});
const records = {};
const failures = {};
const trees = {};
const screenshots = phase === "compare";

try {
  const revisions =
    phase === "review-red"
      ? { review: reviewed }
      : phase === "red"
        ? { before: baseline }
        : { before: baseline, after: undefined };
  for (const [version, revision] of Object.entries(revisions)) {
    const css = await stylesheet("style.css", revision);
    const result = (records[version] = {
      revision: revision ?? "working tree",
      cssSha256: createHash("sha256").update(css).digest("hex"),
      measurements: [],
      checks: [],
    });
    failures[version] = [];
    const confirm = (id, passed, detail) => {
      result.checks.push({ id, passed, detail });
      if (!passed) failures[version].push(id);
    };
    const measure = (id, first, second, minimum) => {
      const ratio = contrast(first, second);
      result.measurements.push({ id, first, second, ratio, minimum });
      confirm(id, ratio >= minimum, ratio);
    };

    for (const mode of ["none", "active"]) {
      await runScene("availability", viewports[0], mode, async (page) => {
        for (const control of ["observe", "paste"]) {
          const available = await readStyle(
            check(page, `available-${control}`),
          );
          const name = `unavailable-${control}`;
          const unavailable = await readStyle(check(page, name));
          confirm(
            `${mode}/${name}:線種で識別`,
            available.borderStyle === "solid" &&
              unavailable.borderStyle === "dashed",
            [available.borderStyle, unavailable.borderStyle],
          );
          await focusByTab(page, name);
          const focused = await readStyle(check(page, name));
          confirm(
            `${mode}/${name}:破線と輪郭を両方表示`,
            focused.borderStyle === "dashed" &&
              focused.outlineStyle === "solid" &&
              focused.outlineFits,
          );
          if (focused.borderStyle === "dashed") {
            measure(
              `${mode}/${name}:破線/面`,
              focused.border,
              focused.surface,
              3,
            );
            measure(
              `${mode}/${name}:輪郭/周囲`,
              focused.outline,
              focused.outside,
              3,
            );
          }
          if (mode === "active")
            await shot(page, `availability-forced-${control}`);
        }
      });
    }
    if (phase === "review-red") continue;

    await runScene("observation", viewports[0], "active", async (page) => {
      await focusByTab(page, "nav-current");
      const nav = await readStyle(check(page, "nav-current"));
      confirm("forced-colors:選択印", nav.underline);
      confirm(
        "forced-colors:フォーカス",
        nav.outlineStyle === "solid" && nav.outline !== nav.outside,
      );
      await shot(page, "observation-forced-colors");
    });
    await runScene("settings", viewports[0], "active", async (page) => {
      await focusByTab(page, "invalid-input");
      const input = await readStyle(check(page, "invalid-input"));
      measure(
        "forced-colors/invalid-input:フォーカス",
        input.outline,
        input.outside,
        3,
      );
      for (const name of ["input-error", "warning"]) {
        const alert = await readStyle(check(page, name));
        measure(`forced-colors/${name}:文言/面`, alert.ink, alert.surface, 4.5);
      }
      await shot(page, "settings-forced-colors");
    });
    if (screenshots) {
      for (const name of ["companion", "settings"]) {
        await runScene(name, viewports[0], "none", async (page) => {
          await focusByTab(page, scenes[name].focus);
          await shot(page, `${name}-grayscale`, {
            style: "html { filter: grayscale(1); }",
          });
        });
      }
    }

    for (const [name, scene] of Object.entries(scenes)) {
      for (const viewport of viewports) {
        if (!screenshots && viewport !== viewports[0]) continue;
        await runScene(name, viewport, "none", async (page) => {
          await focusByTab(page, "nav-current");
          const current = await readStyle(check(page, "nav-current"));
          confirm(
            `${name}/${viewport.name}:選択中ナビの輪郭`,
            current.outlineFits,
          );
          if (viewport === viewports[0]) {
            const tree = await page.locator("body").ariaSnapshot();
            if (version === "before") trees[name] = tree;
            else
              confirm(
                `${name}:アクセシビリティツリー一致`,
                tree === trees[name],
              );
            await checkContrast(page, name);
          }
          if (name === "garden") {
            await focusByTab(page, "nav-unavailable");
            const nav = await readStyle(check(page, "nav-unavailable"));
            confirm(
              `garden/${viewport.name}:利用不可ナビの輪郭`,
              nav.outlineFits,
            );
            if (viewport === viewports[0]) {
              measure(
                "利用不可ナビ:フォーカス/周囲",
                nav.outline,
                nav.outside,
                3,
              );
              confirm(
                "利用不可ナビ:フォーカスの不透明度",
                nav.opacity === 1,
                nav.opacity,
              );
              if (nav.opacity === 1) {
                measure("利用不可ナビ:文字/面", nav.ink, nav.surface, 4.5);
              }
            }
          }
          await focusByTab(page, scene.focus);
          const focus = await readStyle(check(page, scene.focus));
          confirm(`${name}/${viewport.name}:輪郭の収まり`, focus.outlineFits);
          if (viewport === viewports[0]) {
            measure(`${name}:フォーカス/周囲`, focus.outline, focus.outside, 3);
            if (name === "import") {
              result.checkbox = {
                checked: focus.accent,
                unchecked: (await readStyle(check(page, "unchecked"))).accent,
              };
              await shot(page, "checkbox-checked", {
                clip: await check(page, "checked").boundingBox(),
              });
              await shot(page, "checkbox-unchecked", {
                clip: await check(page, "unchecked").boundingBox(),
              });
            }
          }
          if (name === "observation") await check(page, "primary").hover();
          await shot(page, `${name}-${viewport.name}`);
          if (name === "observation" && viewport === viewports[0])
            await checkDialog(page);
        });
      }
    }

    async function runScene(name, viewport, forcedColors, run) {
      const page = await browser.newPage({
        viewport: { width: viewport.width, height: viewport.height },
        deviceScaleFactor: 1,
        forcedColors,
        offline: true,
      });
      try {
        const textSize = `html { font-size: ${viewport.zoom}%; }`;
        await page.setContent(
          markup(name === "availability" ? availability : scenes[name]).replace(
            "</head>",
            `<style>${css}\n${textSize}</style></head>`,
          ),
        );
        await run(page);
      } finally {
        await page.close();
      }
    }

    async function checkContrast(page, scene) {
      for (const [label, name] of Object.entries(controls[scene] ?? {})) {
        const locator = check(page, name);
        for (const state of ["normal", "hover", "focus", "focus-hover"]) {
          await locator.evaluate((element) => element.blur());
          await page.mouse.move(0, 0);
          if (state.includes("focus")) await focusByTab(page, name);
          if (state.includes("hover")) await locator.hover();
          const style = await readStyle(locator);
          const id = `${name}/${state}`;
          measure(`${id}:文字・アイコン/面`, style.ink, style.surface, 4.5);
          const solidButton = label === "nav" || label === "primary";
          if (solidButton) {
            measure(`${id}:塗り面/外側`, style.surface, style.outside, 3);
          } else {
            measure(`${id}:枠/内側`, style.border, style.surface, 3);
            measure(`${id}:枠/外側`, style.border, style.outside, 3);
          }
          if (state.includes("focus")) {
            measure(`${id}:輪郭/周囲`, style.outline, style.outside, 3);
            if (solidButton) {
              const ring = style.shadow.match(
                /^rgb\([\d, ]+\)(?= 0px 0px 0px 2px$)/,
              )?.[0];
              confirm(`${id}:濃色面の明色の縁`, Boolean(ring));
              if (ring) {
                measure(`${id}:明色の縁/枠`, ring, style.border, 3);
                measure(`${id}:輪郭/明色の縁`, style.outline, ring, 3);
              }
            }
          }
          if (/^selected|^nav$/.test(label)) {
            const labelStyle =
              name === "companion-place"
                ? await readStyle(check(page, "companion-place-label"))
                : style;
            confirm(`${id}:下線`, labelStyle.underline);
            if (labelStyle.underline)
              measure(`${id}:下線/面`, labelStyle.ink, labelStyle.surface, 3);
          }
        }
      }
      const alerts = {
        observation: ["evaluation-warning"],
        garden: ["unavailable-reason"],
        settings: ["input-error", "warning"],
      };
      for (const name of alerts[scene] ?? []) {
        const style = await readStyle(check(page, name));
        measure(`${name}:文言/面`, style.ink, style.surface, 4.5);
      }
    }

    async function checkDialog(page) {
      const envelope = check(page, "envelope");
      await focusByTab(page, "envelope");
      const dialog = page.locator("[data-dialog]");
      await dialog.evaluate((element) => element.showModal());
      confirm(
        "dialog:初期フォーカス",
        await check(page, "dialog-text").evaluate(
          (el) => el === document.activeElement,
        ),
      );
      const textarea = await readStyle(check(page, "dialog-text"));
      measure("dialog:textarea/文字", textarea.ink, textarea.surface, 4.5);
      measure("dialog:textarea/枠・内側", textarea.border, textarea.surface, 3);
      measure("dialog:textarea/枠・外側", textarea.border, textarea.outside, 3);
      measure(
        "dialog:textarea/フォーカス",
        textarea.outline,
        textarea.outside,
        3,
      );
      await page.keyboard.press("Tab");
      confirm(
        "dialog:Tab",
        await check(page, "dialog-cancel").evaluate(
          (el) => el === document.activeElement && el.matches(":focus-visible"),
        ),
      );
      await page.keyboard.press("Shift+Tab");
      confirm(
        "dialog:Shift+Tab",
        await check(page, "dialog-text").evaluate(
          (el) => el === document.activeElement && el.matches(":focus-visible"),
        ),
      );
      await shot(page, "observation-dialog");
      await page.keyboard.press("Escape");
      confirm(
        "dialog:Esc・起点への復帰",
        !(await dialog.isVisible()) &&
          (await envelope.evaluate(
            (el) =>
              el === document.activeElement && el.matches(":focus-visible"),
          )),
      );
    }

    async function shot(page, name, options = {}) {
      if (screenshots || phase === "review-red") {
        await page.screenshot({
          path: join(output, `${name}-${version}.png`),
          animations: "disabled",
          ...options,
        });
      }
    }
  }

  await writeFile(
    join(output, `${phase}.json`),
    JSON.stringify(
      {
        baseline,
        reviewed,
        browser: browser.version(),
        viewports,
        failures,
        ...records,
      },
      null,
      2,
    ) + "\n",
  );
} finally {
  await browser.close();
}

for (const [version, list] of Object.entries(failures)) {
  console.log(
    `${version}: ${records[version].checks.length - list.length}/${records[version].checks.length} passed`,
  );
  console.log(list.join("\n"));
}
if (
  (phase === "red" && failures.before.length > 0) ||
  (phase === "review-red" && failures.review.length > 0) ||
  failures.after?.length > 0
)
  process.exitCode = 1;

async function focusByTab(page, name) {
  for (let index = 0; index < 30; index++) {
    await page.keyboard.press("Tab");
    if (
      await check(page, name).evaluate(
        (el) => el === document.activeElement && el.matches(":focus-visible"),
      )
    )
      return;
  }
  assert.fail(`Tab did not focus ${name}`);
}
