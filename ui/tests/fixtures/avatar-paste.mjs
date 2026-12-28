async function image(color, type) {
  const canvas = document.createElement("canvas");
  canvas.width = 4;
  canvas.height = 2;
  const context = canvas.getContext("2d");
  context.fillStyle = color;
  context.fillRect(0, 0, canvas.width, canvas.height);
  const blob = await new Promise((resolve) => canvas.toBlob(resolve, type));
  return new File([blob], "portrait", { type });
}

function paste(target, file, text) {
  const clipboardData = new DataTransfer();
  if (file) clipboardData.items.add(file);
  if (text) clipboardData.setData("text/plain", text);
  return target.dispatchEvent(
    new ClipboardEvent("paste", {
      clipboardData,
      bubbles: true,
      cancelable: true,
    }),
  );
}

export async function verifyAvatarPaste({ visit, button, wait, check, calls }) {
  const dialog = () => document.querySelector("dialog[open]");
  const area = () => dialog().querySelector(".avatar-paste");
  const icon = () => dialog().querySelector(".avatar-picker img")?.src;
  const issue = () => dialog().querySelector(".avatar-picker [role=alert]");
  const processing = () =>
    dialog().querySelector(".avatar-picker [role=status]");
  const expectWhen = async (description, predicate) => {
    try {
      await wait(predicate);
    } catch (cause) {
      throw new Error(description, { cause });
    }
  };
  const saved = () =>
    calls.filter(
      ({ command, args }) =>
        command === "register_resident" ||
        (command === "apply_change" && args.value.kind === "Agent"),
    );
  const close = async () => {
    const current = dialog();
    let closed = false;
    current.addEventListener(
      "close",
      () => {
        closed = true;
      },
      { once: true },
    );
    current.querySelector(".dialog-heading button").click();
    await expectWhen("the resident dialog did not emit close", () => closed);
  };
  const open = async (label) => {
    button(label).click();
    await expectWhen("resident dialog did not open: " + label, dialog);
    if (!area())
      throw new Error("the resident dialog has no image paste target");
    return dialog().querySelector("form");
  };
  const png = await image("#bd312d", "image/png");
  const jpeg = await image("#275991", "image/jpeg");

  await visit("住人");
  let form = await open("新しい住人を登録");
  form.elements.name.value = "貼り付けで登録";
  check(
    paste(form.elements.name, null, "名前") &&
      paste(form.elements.markdown, null, "SOUL") &&
      !issue(),
    "text inputs do not intercept clipboard events for avatars",
  );
  area().focus();
  check(
    document.activeElement === area() &&
      area().tabIndex === 0 &&
      area().textContent.includes("Ctrl+V") &&
      getComputedStyle(area()).outlineStyle !== "none",
    "the paste target is focusable with a visible shortcut and focus ring",
  );
  check(!paste(area(), png), "the icon field handles the image paste");
  await expectWhen(
    "pasted portrait was not previewed",
    () => icon() && !processing(),
  );
  const preview = dialog().querySelector(".avatar-picker img");
  await wait(() => preview.naturalWidth !== 0);
  check(
    preview.naturalWidth === 128 &&
      preview.naturalHeight === 128 &&
      saved().length === 0,
    "registration previews a normalized portrait without saving",
  );
  const registrationIcon = icon();
  form.requestSubmit();
  form.requestSubmit();
  await expectWhen("saving did not close the resident dialog", () => !dialog());
  const registration = saved()[0];
  check(
    saved().length === 1 &&
      registration.command === "register_resident" &&
      registration.args.value.iconDataUrl === registrationIcon &&
      !registration.args.assessWhenReady &&
      !registration.args.assessMemoryTraits,
    "registration sends the pasted portrait once without evaluations",
  );

  form = await open("設定を見る");
  paste(area(), jpeg);
  await expectWhen(
    "pasted portrait was not previewed",
    () => icon() && !processing(),
  );
  const storedIcon = icon();
  form.requestSubmit();
  await expectWhen("saving did not close the resident dialog", () => !dialog());
  const edit = saved()[1];
  check(
    saved().length === 2 &&
      edit.command === "apply_change" &&
      edit.args.value.value.iconDataUrl === storedIcon &&
      edit.args.value.value.markdown === "登録したSOUL",
    "editing sends the JPEG as a PNG through the existing save path",
  );

  form = await open("設定を見る");
  check(icon() === storedIcon, "the saved image reappears in the editor");
  const pngBytes = new Uint8Array(await png.arrayBuffer());
  const largeHeader = pngBytes.slice();
  new DataView(largeHeader.buffer).setUint32(16, 4097);
  for (const [file, text, expected] of [
    [null, "画像ではない文字列", /画像.*ありません/],
    [null, null, /画像.*ありません/],
    [
      new File(["not an image"], "fake.png", { type: "image/png" }),
      null,
      /^PNG・JPEGの画像を選んでください。$/,
    ],
    [new File([largeHeader], "wide.png", { type: "image/png" }), null, /4,096/],
    [
      new File([pngBytes.slice(0, 24)], "truncated.png", {
        type: "image/png",
      }),
      null,
      /読み込めません/,
    ],
    [
      new File([new Uint8Array(5 * 1024 * 1024 + 1)], "large.png", {
        type: "image/png",
      }),
      null,
      /5MB/,
    ],
  ]) {
    paste(area(), file, text);
    await expectWhen(
      "missing rejection notice for " + (file?.name ?? "image-free paste"),
      () => issue() && !processing() && expected.test(issue().textContent),
    );
    check(
      icon() === storedIcon && saved().length === 2,
      "invalid paste preserves the saved image",
    );
  }

  paste(area(), png);
  await expectWhen(
    "the unsaved draft was not previewed",
    () => icon() && icon() !== storedIcon && !processing(),
  );
  await close();
  form = await open("設定を見る");
  check(
    icon() === storedIcon && saved().length === 2,
    "closing without saving discards the pasted draft",
  );

  const decode = globalThis.createImageBitmap;
  let resume;
  let attempts = 0;
  globalThis.createImageBitmap = (...args) => {
    attempts++;
    return new Promise((resolve) => {
      resume = async () => resolve(await decode(...args));
    });
  };
  try {
    paste(area(), png);
    await expectWhen(
      "the delayed decoder did not start",
      () => resume && processing(),
    );
    paste(area(), jpeg);
    const remove = [...form.querySelectorAll("button")].find(
      (b) => b.textContent === "アイコンを削除",
    );
    form.requestSubmit();
    check(
      remove.disabled &&
        form.querySelector('input[type="file"]').disabled &&
        icon() === storedIcon &&
        saved().length === 2,
      "conversion prevents removal and submission",
    );
    await close();
    await open("設定を見る");
    let decoded = false;
    void resume().then(() => {
      decoded = true;
    });
    await expectWhen("the delayed decode did not finish", () => decoded);
    await new Promise((resolve) => setTimeout(resolve, 50));
    check(
      attempts === 1 &&
        icon() === storedIcon &&
        !processing() &&
        saved().length === 2,
      "repeat paste and a late result after closing cannot change the image",
    );
    await close();
  } finally {
    globalThis.createImageBitmap = decode;
  }
}
