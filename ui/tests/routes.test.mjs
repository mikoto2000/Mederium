import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { RouteReviewForm } from "../../.test-build/RouteConsentPanel.js";

test("HTTP review names the approved destination, body risk and separate key confirmation", () => {
  const html = renderToStaticMarkup(
    React.createElement(RouteReviewForm, {
      review: {
        reviewId: "r",
        connectionId: "c",
        connectionRevision: 1,
        approvalRevision: 0,
        url: "http://fixture.local:8888/v1",
        addresses: ["192.168.8.2:8888"],
        network: "test-network",
        interface: 7,
        authMode: "bearer",
        plaintext: true,
        expiresInMs: 120000,
      },
      busy: false,
      onApprove: () => {},
    }),
  );
  assert.match(html, /192\.168\.8\.2:8888/);
  assert.doesNotMatch(html, /test-network|インターフェース/);
  assert.match(html, /盗聴・改ざん/);
  assert.match(html, /専用の制限キー/);
  assert.match(html, /平文/);
  assert.match(html, /name="bodyConsent"/);
  assert.match(html, /name="keyConsent"/);
  assert.match(html, /disabled=""/);
  assert.doesNotMatch(html, /type="password"/);
});

test("HTTPS review has no plaintext exception control and renders provider strings as text", () => {
  const html = renderToStaticMarkup(
    React.createElement(RouteReviewForm, {
      review: {
        reviewId: "r",
        connectionId: "c",
        connectionRevision: 1,
        approvalRevision: 0,
        url: "https://fixture.invalid/v1",
        addresses: ["8.8.8.8:443"],
        network: "<img src=x onerror=alert(1)>",
        interface: 7,
        authMode: "none",
        plaintext: false,
        expiresInMs: 120000,
      },
      busy: false,
      onApprove: () => {},
    }),
  );
  assert.doesNotMatch(html, /name="bodyConsent"|name="keyConsent"|<img/);
  assert.doesNotMatch(html, /&lt;img/);
  assert.match(html, /証明書/);
  assert.match(html, /2分/);
});
