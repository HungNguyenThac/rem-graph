import assert from "node:assert/strict";
import test from "node:test";
import {
  BRANCH_IDS,
  LAYER_LENS_BRANCHES,
  LAYER_LENS_COPY,
  LAYER_LENS_TARGET,
  branchVisibility,
  isTabPanelHidden,
  nextTabIndexForKey,
  resolveCompareLocale,
} from "../../src/.vitepress/theme/blueprint/layerLensCompare.ts";
import { SHOTS, STATION_LABELS } from "../../src/.vitepress/theme/blueprint/world.ts";

test("Layer-Lens branch data matches verified T2 Click 8.1.7 evidence", () => {
  assert.equal(LAYER_LENS_TARGET.symbol, "strip_ansi");
  assert.equal(LAYER_LENS_TARGET.file, "src/click/_compat.py");
  assert.equal(LAYER_LENS_TARGET.line, 485);
  assert.equal(LAYER_LENS_TARGET.affectedSymbols, 10);

  assert.deepEqual(BRANCH_IDS, ["a", "b"]);
  assert.equal(LAYER_LENS_BRANCHES.a.ref, "main");
  assert.equal(LAYER_LENS_BRANCHES.a.callerFile, "src/click/termui.py");
  assert.equal(LAYER_LENS_BRANCHES.a.callerSymbol, "unstyle");
  assert.equal(LAYER_LENS_BRANCHES.a.callerLine, 591);

  assert.equal(LAYER_LENS_BRANCHES.b.ref, "fixture/plain-output");
  assert.equal(LAYER_LENS_BRANCHES.b.callerFile, "src/click/termui.py");
  assert.equal(LAYER_LENS_BRANCHES.b.callerSymbol, "plain_terminal_text");
  assert.equal(LAYER_LENS_BRANCHES.b.callerLine, 603);
});

test("branchVisibility isolates branch A and B markers while keeping both visible in SSR mode", () => {
  assert.deepEqual(branchVisibility("both"), { showA: true, showB: true });
  assert.deepEqual(branchVisibility("a"), { showA: true, showB: false });
  assert.deepEqual(branchVisibility("b"), { showA: false, showB: true });

  // Layer-Lens SVG labels have explicit branch tags so branch A markers vanish in B and vice versa
  const labels = STATION_LABELS["layer-lens"];
  assert.ok(labels.some((l) => l.branch === "a" && l.text.includes("unstyle:591")));
  assert.ok(labels.some((l) => l.branch === "b" && l.text.includes("plain_terminal_text:603")));
  assert.ok(labels.some((l) => l.branch === "shared" && l.text.includes("strip_ansi")));
  assert.ok(SHOTS["layer-lens"].viewBox.length > 0);
});

test("resolveCompareLocale maps VitePress lang tags cleanly across ZH, EN, and VI", () => {
  assert.equal(resolveCompareLocale("zh-CN"), "zh");
  assert.equal(resolveCompareLocale("zh"), "zh");
  assert.equal(resolveCompareLocale("en"), "en");
  assert.equal(resolveCompareLocale("en-US"), "en");
  assert.equal(resolveCompareLocale("vi"), "vi");
  assert.equal(resolveCompareLocale("vi-VN"), "vi");
  assert.equal(resolveCompareLocale(""), "en");
});

test("localized ARIA and control copy exists and is distinct across EN, ZH, and VI", () => {
  const locales = ["en", "zh", "vi"];
  const tablistLabels = new Set();

  for (const locale of locales) {
    const copy = LAYER_LENS_COPY[locale];
    assert.ok(copy.tablistLabel.trim().length > 0);
    assert.ok(copy.sharedBadge.trim().length > 0);
    assert.ok(copy.affectedSummary.includes("10"));
    tablistLabels.add(copy.tablistLabel);

    for (const branch of BRANCH_IDS) {
      assert.ok(copy.branches[branch].tabLabel.includes(branch.toUpperCase()));
      assert.ok(copy.branches[branch].markerLabel.includes(branch.toUpperCase()));
      assert.ok(copy.branches[branch].flowNote.trim().length > 0);
    }
  }

  assert.equal(tablistLabels.size, 3);
});

test("isTabPanelHidden keeps both panels visible before hydration and hides only the inactive panel after", () => {
  assert.equal(isTabPanelHidden(false, "a", "a"), false);
  assert.equal(isTabPanelHidden(false, "a", "b"), false);
  assert.equal(isTabPanelHidden(true, "a", "a"), false);
  assert.equal(isTabPanelHidden(true, "a", "b"), true);
  assert.equal(isTabPanelHidden(true, "b", "a"), true);
  assert.equal(isTabPanelHidden(true, "b", "b"), false);
});

test("nextTabIndexForKey handles horizontal tablist keys and ignores vertical scroll keys", () => {
  assert.equal(nextTabIndexForKey("ArrowRight", 0, 2), 1);
  assert.equal(nextTabIndexForKey("ArrowRight", 1, 2), 0);
  assert.equal(nextTabIndexForKey("ArrowLeft", 0, 2), 1);
  assert.equal(nextTabIndexForKey("ArrowLeft", 1, 2), 0);
  assert.equal(nextTabIndexForKey("Home", 1, 2), 0);
  assert.equal(nextTabIndexForKey("End", 0, 2), 1);
  assert.equal(nextTabIndexForKey("ArrowDown", 0, 2), null);
  assert.equal(nextTabIndexForKey("ArrowUp", 1, 2), null);
  assert.equal(nextTabIndexForKey("Enter", 0, 2), null);
  assert.equal(nextTabIndexForKey("ArrowRight", 0, 0), null);
});
