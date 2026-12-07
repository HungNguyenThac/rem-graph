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
  TERMS_STATION,
  buildAgentRobot,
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
    const parts = shot.viewBox.split(" ").map(Number);
    assert.equal(parts.length, 4);
    assert.ok(parts.every(Number.isFinite));
    assert.ok(parts[2] > 0 && parts[3] > 0);
    assert.ok(!seenViewBoxes.has(shot.viewBox), `duplicate viewBox for ${id}`);
    seenViewBoxes.add(shot.viewBox);

    assert.equal(shot.spotlight[id], 1);
    const robot = buildAgentRobot(shot.agentAt.u, shot.agentAt.v, shot.agentAt.z);
    assert.ok(robot.base.top.length > 0);
  }

  // Overview shot frames a wider area than individual close-up shots
  const overviewWidth = Number(SHOTS.overview.viewBox.split(" ")[2]);
  const termsWidth = Number(SHOTS.terms.viewBox.split(" ")[2]);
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
