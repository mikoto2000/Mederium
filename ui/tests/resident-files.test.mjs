import assert from "node:assert/strict";
import test from "node:test";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ResidentFileExport,
  ResidentFileImport,
  ResidentImportDetails,
} from "../../.test-build/ResidentFiles.js";

const command = async () => true;
const target = {
  worldId: "world",
  worldRevision: 1,
  placeId: "place",
  placeRevision: 2,
  operationContext: { sessionId: "session", epoch: "0" },
};
const service = { memoryAvailable: true };
const preview = {
  id: "native-operation",
  kind: "copy",
  name: "ミモザ",
  soul: "庭で過ごす。",
  iconDataUrl: null,
  worldName: "森",
  placeName: "窓辺",
  sameName: true,
  existing: null,
};

test("the receive screen describes an independent copy and shows only preview fields", () => {
  const html = renderToStaticMarkup(
    React.createElement(ResidentImportDetails, {
      preview: { ...preview, privateMemory: "PRIVATE-MEMORY-SENTINEL" },
    }),
  );
  assert.match(html, /ミモザ/);
  assert.match(html, /庭で過ごす。/);
  assert.match(html, /窓辺/);
  assert.match(html, /未参加・モデル未設定/);
  assert.match(html, /元の住人はそのまま/);
  assert.match(html, /同じ名前/);
  assert.match(html, /このファイルは暗号化されていません/);
  assert.match(html, /本人の非公開記憶/);
  assert.doesNotMatch(html, /PRIVATE-MEMORY-SENTINEL/);
});

test("a definition-only preview discloses free text without the memory warning", () => {
  const html = renderToStaticMarkup(
    React.createElement(ResidentImportDetails, {
      preview: { ...preview, kind: "definition" },
    }),
  );
  assert.match(html, /定義のみ/);
  assert.match(html, /暗号化されていません。自由記述の共有範囲/);
  assert.doesNotMatch(html, /本人の非公開記憶/);
});

test("the copy paths use Native file dialogs and disclose plain ZIP content", () => {
  const props = { service, target, busy: false, stopped: true, command };
  const html = renderToStaticMarkup(
    React.createElement(
      React.Fragment,
      {},
      React.createElement(ResidentFileExport, {
        ...props,
        resident: { id: "resident", name: "ミモザ", revision: 3 },
      }),
      React.createElement(ResidentFileImport, props),
    ),
  );
  assert.match(html, /記憶付き複製/);
  assert.doesNotMatch(html, /記憶付き移住|受入確認票|退役/);
  assert.match(html, /暗号化されません/);
  assert.match(html, /住人ファイルは暗号化されていません/);
  assert.match(html, /本人の非公開記憶/);
  assert.match(html, /端末のダイアログ/);
  assert.doesNotMatch(html, /合言葉/);
  assert.doesNotMatch(html, /type="(?:file|password)"/);
});

test("a repeated file identifies the first destination, even after its resident was deleted", () => {
  const html = renderToStaticMarkup(
    React.createElement(ResidentImportDetails, {
      preview: {
        ...preview,
        worldName: "追加先の世界B",
        placeName: "追加先の場B",
        existing: {
          residentId: "first-resident-id",
          worldId: "world-a",
          placeId: "place-a",
          worldName: "初回登録の世界A",
          placeName: "初回登録の場A",
          deleted: true,
        },
      },
    }),
  );
  assert.match(html, /初回登録先/);
  assert.match(html, /初回登録の世界A/);
  assert.match(html, /初回登録の場A/);
  assert.match(html, /first-resident-id/);
  assert.match(html, /削除済み/);
  assert.match(html, /追加登録先/);
  assert.match(html, /追加先の世界B/);
});
