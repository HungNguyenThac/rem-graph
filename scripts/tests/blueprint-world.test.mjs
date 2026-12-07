import assert from "node:assert/strict";
import test from "node:test";
import {
  CLI_MCP_STATION,
  DIAMOND_TRACKS,
  DRAFTING_GRID,
  FLOWS_STATION,
  LAYER_LENS_STATION,
  SHOTS,
  STATIONS,
  STATION_LABELS,
  TERMS_STATION,
  buildAgentRobot,
  labelBounds,
  parseViewBox,
  worldToIso,
} from "../../src/.vitepress/theme/blueprint/world.ts";

test("four stations form an exact 30-degree isometric diamond", () => {
  assert.equal(STATIONS.length, 4);
  const [terms, flows, lens, overview] = STATIONS;

  assert.equal(terms.id, "terms");
  assert.equal(flows.id, "flows");
  assert.equal(lens.id, "layer-lens");
  assert.equal(overview.id, "overview");

  // Left (Terms) and Right (Layer-Lens) are horizontally symmetric on y = 0
  assert.equal(terms.center.y, 0);
  assert.equal(lens.center.y, 0);
  assert.equal(terms.center.x, -lens.center.x);
  assert.ok(terms.center.x < 0);

  // Top (Flows) and Bottom (CLI/MCP) are vertically symmetric on x = 0
  assert.equal(flows.center.x, 0);
  assert.equal(overview.center.x, 0);
  assert.equal(flows.center.y, -overview.center.y);
  assert.ok(flows.center.y < 0);
});

test("worldToIso elevation lifts y without shifting x", () => {
  const ground = worldToIso(4, -2, 0);
  const raised = worldToIso(4, -2, 2);
  assert.equal(raised.x, ground.x);
  assert.ok(raised.y < ground.y);
});

test("all four shots expose valid distinct viewBoxes and spotlight active station", () => {
  const ids = ["terms", "flows", "layer-lens", "overview"];
  const seenViewBoxes = new Set();

  for (const id of ids) {
    const shot = SHOTS[id];
    assert.ok(shot, `missing shot ${id}`);
    const vb = parseViewBox(shot.viewBox);
    assert.ok(
      Number.isFinite(vb.x) && Number.isFinite(vb.y) && vb.width > 0 && vb.height > 0,
      `invalid viewBox for ${id}: ${shot.viewBox}`,
    );
    assert.ok(!seenViewBoxes.has(shot.viewBox), `duplicate viewBox for ${id}`);
    seenViewBoxes.add(shot.viewBox);

    assert.equal(shot.spotlight[id], 1);
    const robot = buildAgentRobot(shot.agentAt.u, shot.agentAt.v, shot.agentAt.z);
    assert.ok(robot.base.top.length > 0);
  }

  // Overview shot frames a wider area than individual close-up shots
  const overviewWidth = parseViewBox(SHOTS.overview.viewBox).width;
  const termsWidth = parseViewBox(SHOTS.terms.viewBox).width;
  assert.ok(overviewWidth > termsWidth * 2);
});

test("shared geometry contains drafting grid, 4 tracks, and all 4 station primitives", () => {
  assert.ok(DRAFTING_GRID.minor.startsWith("M"));
  assert.ok(DRAFTING_GRID.major.startsWith("M"));
  assert.equal(DIAMOND_TRACKS.length, 4);
  assert.equal(TERMS_STATION.gate.sides.length, 4);
  assert.ok(FLOWS_STATION.edgeA.length > 0);
  assert.equal(LAYER_LENS_STATION.dropRays.length, 4);
  assert.ok(CLI_MCP_STATION.cliEdge.length > 0);
  assert.ok(CLI_MCP_STATION.mcpEdge.length > 0);
});

test("all active labels fit inside their shot viewBox with zero pairwise overlap", () => {
  const ids = ["terms", "flows", "layer-lens", "overview"];
  for (const id of ids) {
    const vb = parseViewBox(SHOTS[id].viewBox);
    const labels = STATION_LABELS[id];
    assert.ok(labels.length >= 4, `expected labels for ${id}`);

    const boxes = labels.map((label) => ({ label, rect: labelBounds(label) }));
    for (const { label, rect } of boxes) {
      assert.ok(
        rect.x >= vb.x &&
          rect.x + rect.width <= vb.x + vb.width &&
          rect.y >= vb.y &&
          rect.y + rect.height <= vb.y + vb.height,
        `${id}: label ${label.id} (${JSON.stringify(rect)}) clips outside viewBox ${JSON.stringify(vb)}`,
      );
    }

    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i];
        const b = boxes[j];
        const overlapX =
          Math.min(a.rect.x + a.rect.width, b.rect.x + b.rect.width) - Math.max(a.rect.x, b.rect.x);
        const overlapY =
          Math.min(a.rect.y + a.rect.height, b.rect.y + b.rect.height) -
          Math.max(a.rect.y, b.rect.y);
        assert.ok(
          !(overlapX > 0 && overlapY > 0),
          `${id}: labels ${a.label.id} and ${b.label.id} overlap by ${overlapX.toFixed(1)}x${overlapY.toFixed(1)}`,
        );
      }
    }
  }

  // Overview CLI and MCP exit pills share a horizontal baseline
  const cliExit = STATION_LABELS.overview.find((l) => l.id === "overview-cli-exit");
  const mcpExit = STATION_LABELS.overview.find((l) => l.id === "overview-mcp-exit");
  assert.ok(cliExit && mcpExit);
  assert.equal(cliExit.pos.y, mcpExit.pos.y);
});
