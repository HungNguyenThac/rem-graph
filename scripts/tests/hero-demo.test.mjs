import assert from "node:assert/strict";
import test from "node:test";
import { DEMO_DURATION_SEC, DEMO_SHOTS } from "../../src/.vitepress/theme/demo/shots.ts";
import {
  clampCanvasDimensions,
  clampShotIndex,
  shouldRunDemo,
} from "../../src/.vitepress/theme/demo/playback.ts";
import { IsometricDemoEngine } from "../../src/.vitepress/theme/demo/engine.ts";

function createMockCanvas() {
  let fillCalls = 0;
  let measureTextCalls = 0;
  const fillStyles = [];
  let currentFillStyle = "";

  const ctx = {
    get fillStyle() {
      return currentFillStyle;
    },
    set fillStyle(val) {
      currentFillStyle = String(val);
    },
    strokeStyle: "",
    lineWidth: 1,
    lineCap: "butt",
    lineJoin: "miter",
    globalAlpha: 1,
    font: "",
    textAlign: "start",
    textBaseline: "alphabetic",
    set shadowBlur(_val) {
      throw new Error("ctx.shadowBlur must never be used in IsometricDemoEngine");
    },
    save() {},
    restore() {},
    setTransform() {},
    beginPath() {},
    closePath() {},
    moveTo() {},
    lineTo() {},
    quadraticCurveTo() {},
    arc() {},
    ellipse() {},
    rect() {},
    setLineDash() {},
    fill() {
      fillCalls++;
    },
    stroke() {},
    fillRect() {
      fillCalls++;
      fillStyles.push(currentFillStyle);
    },
    fillText() {},
    measureText(text) {
      measureTextCalls++;
      return { width: String(text).length * 7 };
    },
    createLinearGradient() {
      return { addColorStop() {} };
    },
  };

  const canvas = {
    width: 1280,
    height: 720,
    getContext(kind) {
      return kind === "2d" ? ctx : null;
    },
  };

  return {
    canvas,
    getFillCalls: () => fillCalls,
    getMeasureTextCalls: () => measureTextCalls,
    getLastPaperFill: () => fillStyles[fillStyles.length - 1] ?? "",
  };
}

function withMockRaf(fn) {
  const prevReq = globalThis.requestAnimationFrame;
  const prevCancel = globalThis.cancelAnimationFrame;
  let nextId = 1;
  const active = new Map();

  globalThis.requestAnimationFrame = (cb) => {
    const id = nextId++;
    active.set(id, cb);
    return id;
  };
  globalThis.cancelAnimationFrame = (id) => {
    active.delete(id);
  };

  try {
    fn({
      activeCount: () => active.size,
      stepAll: (ts) => {
        const entries = [...active.entries()];
        active.clear();
        for (const [, cb] of entries) cb(ts);
      },
    });
  } finally {
    globalThis.requestAnimationFrame = prevReq;
    globalThis.cancelAnimationFrame = prevCancel;
  }
}

test("DEMO_SHOTS defines 6 contiguous English scenes with zero banned KPI or tracker copy", () => {
  assert.equal(DEMO_SHOTS.length, 6);
  assert.equal(DEMO_SHOTS[0].startSec, 0);
  assert.equal(DEMO_SHOTS[DEMO_SHOTS.length - 1].endSec, DEMO_DURATION_SEC);

  const ids = new Set();
  const forbidden = ["jira", "linear", "sub-millisecond", "firlab", "codegraph-rust", "90%", "10x"];

  for (let i = 0; i < DEMO_SHOTS.length; i++) {
    const shot = DEMO_SHOTS[i];
    assert.equal(shot.index, i);
    assert.ok(!ids.has(shot.id), `duplicate shot id ${shot.id}`);
    ids.add(shot.id);
    assert.ok(shot.shortLabel.trim().length > 0);
    assert.ok(shot.title.trim().length > 0);
    assert.ok(shot.summary.trim().length > 0);
    assert.ok(shot.endSec > shot.startSec);
    if (i > 0) {
      assert.equal(shot.startSec, DEMO_SHOTS[i - 1].endSec);
    }

    const combined = `${shot.shortLabel} ${shot.title} ${shot.summary}`.toLowerCase();
    for (const token of forbidden) {
      assert.ok(!combined.includes(token), `shot ${shot.id} contains forbidden token ${token}`);
    }
  }
});

test("shouldRunDemo enforces 0% CPU stop conditions across pause, viewport, content-visibility, tab, backend, and dispose", () => {
  const base = {
    userPaused: false,
    intersecting: true,
    contentSkipped: false,
    tabVisible: true,
    backendActive: true,
    disposed: false,
  };
  assert.equal(shouldRunDemo(base), true);
  assert.equal(shouldRunDemo({ ...base, userPaused: true }), false);
  assert.equal(shouldRunDemo({ ...base, intersecting: false }), false);
  assert.equal(shouldRunDemo({ ...base, contentSkipped: true }), false);
  assert.equal(shouldRunDemo({ ...base, tabVisible: false }), false);
  assert.equal(shouldRunDemo({ ...base, backendActive: false }), false);
  assert.equal(shouldRunDemo({ ...base, disposed: true }), false);
});

test("clampShotIndex wraps indices cleanly and clampCanvasDimensions caps DPR at 2x while preserving narrow mobile aspect", () => {
  assert.equal(clampShotIndex(0, 6), 0);
  assert.equal(clampShotIndex(6, 6), 0);
  assert.equal(clampShotIndex(-1, 6), 5);
  assert.equal(clampShotIndex(13, 6), 1);

  const retina = clampCanvasDimensions(960, 540, 3);
  assert.equal(retina.dpr, 2);
  assert.equal(retina.backingWidth, 1920);
  assert.equal(retina.backingHeight, 1080);

  const mobile = clampCanvasDimensions(288, 162, 2);
  assert.equal(mobile.width, 288);
  assert.equal(mobile.height, 162);
  assert.equal(mobile.backingWidth, 576);
  assert.equal(mobile.backingHeight, 324);
});

test("IsometricDemoEngine renders crisp paused frames, snaps shots, caches measureText, and cancels rAF on pause/dispose", () => {
  withMockRaf((raf) => {
    const hudEvents = [];
    const mock = createMockCanvas();
    const engine = new IsometricDemoEngine(mock.canvas, {
      theme: "light",
      width: 640,
      height: 360,
      dpr: 2.5,
      onHudChange: (state) => hudEvents.push(state),
    });

    // DPR capped at 2x
    assert.equal(mock.canvas.width, 1280);
    assert.equal(mock.canvas.height, 720);
    assert.equal(raf.activeCount(), 0);
    assert.equal(mock.getLastPaperFill(), "#f8f8f5");

    // Dark theme switch while paused re-renders with dark paper and 0 rAFs
    engine.setTheme("dark");
    assert.equal(raf.activeCount(), 0);
    assert.equal(mock.getLastPaperFill(), "#0f172a");

    // Jumping across all 6 shots while paused immediately updates HUD without scheduling rAF
    engine.jumpToShot(5);
    assert.equal(raf.activeCount(), 0);
    const overviewHud = hudEvents[hudEvents.length - 1];
    assert.equal(overviewHud.shotIndex, 5);
    assert.equal(overviewHud.agents, 40);
    assert.equal(overviewHud.indexMode, "SHARED");
    assert.equal(overviewHud.branchMode, "LAYER-LENS");

    engine.jumpToShot(0);
    const termsHud = hudEvents[hudEvents.length - 1];
    assert.equal(termsHud.shotIndex, 0);
    assert.equal(termsHud.agents, 1);
    assert.equal(termsHud.indexMode, "LOCAL");
    assert.equal(termsHud.branchMode, "BASE");

    // measureText cache prevents redundant calls across repeated frames on the same shot
    const beforeCacheCheck = mock.getMeasureTextCalls();
    engine.renderOnce();
    assert.equal(mock.getMeasureTextCalls(), beforeCacheCheck);

    // start() schedules rAF, pause() and dispose() cancel completely (0 active rAFs)
    engine.start();
    assert.equal(raf.activeCount(), 1);
    raf.stepAll(16);
    assert.equal(raf.activeCount(), 1);

    engine.pause();
    assert.equal(raf.activeCount(), 0);

    engine.start();
    assert.equal(raf.activeCount(), 1);
    engine.dispose();
    assert.equal(raf.activeCount(), 0);
  });
});
