<script setup lang="ts">
import { onMounted, ref } from "vue";

interface MechanismItem {
  id: string;
  num: string;
  label: string;
  title: string;
  badge: string;
  summary: string;
  lightSrc: string;
  darkSrc: string;
  alt: string;
  caption: string;
  facts: readonly { key: string; value: string }[];
}

const MECHANISMS: readonly MechanismItem[] = [
  {
    id: "overview",
    num: "00",
    label: "Architecture",
    title: "One Local Index, Zero LLM Calls, Three Consumers",
    badge: "38 Languages · SQLite/FTS5",
    summary:
      "Tree-sitter parses source files into deterministic symbol and call graphs stored in SQLite/FTS5 alongside an optional 32 MB static embedding table. One local engine serves CLI, MCP (stdio & HTTP), and the read-only Browser Viewer with identical results.",
    lightSrc: "/rem-graph-overview-light.webp",
    darkSrc: "/rem-graph-overview-dark.webp",
    alt: "RemGraph system architecture: Tree-sitter AST, Terms, Flows, and 32 MB static embeddings feed a single SQLite/FTS5 Layer-Lens store and Shared Daemon serving MCP, native CLI, and the local Browser Viewer.",
    caption:
      "End-to-end RemGraph architecture — deterministic parsing, domain Terms & Flows, MVCC Layer-Lens storage, Shared Daemon, and CLI / MCP / Browser UI consumers.",
    facts: [
      {
        key: "Extraction",
        value: "Tree-sitter + custom extractors (Vue, Svelte, Astro, Godot, Razor)",
      },
      { key: "Storage", value: "Local SQLite + FTS5 + shared mmap vector segment" },
      { key: "Surfaces", value: "CLI, MCP server (stdio/HTTP), and local Browser Viewer" },
    ],
  },
  {
    id: "terms",
    num: "01",
    label: "Terms",
    title: "Deterministic Vocabulary Bridge (.rem-graph/terms.json)",
    badge: "CI-Checked · terms check",
    summary:
      "Plain-language tickets, product terminology, and multilingual phrasing rarely match code identifiers verbatim. Terms maps team vocabulary straight to exact symbols before semantic ranking—and fails loudly in CI if a target symbol moves or is renamed.",
    lightSrc: "/rem-graph-terms-light.webp",
    darkSrc: "/rem-graph-terms-dark.webp",
    alt: "RemGraph Terms mechanism: maps human and multilingual domain phrases via .rem-graph/terms.json (with ignore_diacritics and terms check CI guard) directly to exact code symbols.",
    caption:
      "Terms bridges business language and multilingual phrasing directly to exact symbols in explore and semantic search.",
    facts: [
      { key: "Config", value: ".rem-graph/terms.json with ignore_diacritics = true" },
      {
        key: "CI Guard",
        value: "rem-graph terms check fails if target symbols rename or disappear",
      },
      {
        key: "Effect",
        value: "Applies deterministically at the start of explore and semantic queries",
      },
    ],
  },
  {
    id: "flows",
    num: "02",
    label: "Flows",
    title: "Declare End-to-End Business Behaviors Once",
    badge: "Guardrails · flows touched",
    summary:
      "Static AST edges trace direct calls, while declared flows bridge runtime event buses, UI screens, E2E tests, and architectural note guardrails. Agents see which flows a question or diff touches so they extend existing behavior instead of duplicating services.",
    lightSrc: "/rem-graph-flows-light.webp",
    darkSrc: "/rem-graph-flows-dark.webp",
    alt: "RemGraph Flows mechanism: .rem-graph/flows/*.json declares entry, logic with guardrail note, event, UI, and test steps verified by flows check and surfaced by explore and flows touched.",
    caption:
      "Flows connects static AST edges with async events, UI screens, E2E tests, and anti-duplication guardrails.",
    facts: [
      {
        key: "Declaration",
        value: ".rem-graph/flows/<id>.json (entry → logic → event → ui → test)",
      },
      {
        key: "Diff Audit",
        value: "rem-graph flows touched maps git diffs to affected business flows",
      },
      { key: "Verification", value: "rem-graph flows check + Observed calls (index) cross-check" },
    ],
  },
  {
    id: "layer-lens",
    num: "03",
    label: "Layer-Lens",
    title: "One Shared Physical Store Across Parallel Worktrees",
    badge: "MVCC Epochs · Branch Isolation",
    summary:
      "The main branch holds the root layer in versioned physical tables (l_nodes, l_edges, l_files, l_chunks) and one shared mmap vector segment. Each child worktree (init --parent) stores only delta rows plus hidden tombstones, exposed through per-connection SQLite views with zero query rewrites.",
    lightSrc: "/rem-graph-layer-lens-light.webp",
    darkSrc: "/rem-graph-layer-lens-dark.webp",
    alt: "RemGraph Layer-Lens architecture: Clean main root daemon and physical versioned l_* tables plus shared mmap embeddings serve isolated per-worktree child layers via temporary SQLite views and INSTEAD OF triggers.",
    caption:
      "Layer-Lens gives every ticket worktree an isolated branch view over one shared SQLite store and mmap vector segment.",
    facts: [
      {
        key: "Storage",
        value: "Versioned l_* tables (rid, layer, born, died) + hidden tombstones",
      },
      { key: "Isolation", value: "Per-connection temp SQLite views + INSTEAD OF triggers" },
      { key: "Lifecycle", value: "rem-graph init --parent A and rem-graph sync --reanchor" },
    ],
  },
  {
    id: "daemon",
    num: "04",
    label: "Shared Daemon",
    title: "One Warm Local Process for Multiple Agents & IDEs",
    badge: "WAL + Lock · Zero Dropped Calls",
    summary:
      "Run Claude Code, Cursor, Zed, Codex, Copilot, CLI scripts, and the Browser Viewer concurrently against one warm daemon holding a single query cache, one 32 MB embedding table, and an OS-locked writer.pid—with hot-reloaded memory/log limits and automatic in-process fallback.",
    lightSrc: "/rem-graph-daemon-light.webp",
    darkSrc: "/rem-graph-daemon-dark.webp",
    alt: "RemGraph Shared Daemon architecture: multiplexes concurrent MCP, CLI, and Browser UI sessions onto one warm local daemon with share_queries, memory_limit_mb, log_retention_days, WAL locking, and zero-downtime fallback.",
    caption:
      "Shared Daemon multiplexes concurrent IDE and agent sessions onto one warm cache with bounded memory and zero-downtime fallback.",
    facts: [
      {
        key: "Multiplexing",
        value: "share_queries = true routes all MCP sessions to one warm cache",
      },
      {
        key: "Guardrails",
        value: "Hot-reloaded memory_limit_mb and log_retention_days in config.toml",
      },
      {
        key: "CI Mode",
        value: "REM_GRAPH_NO_DAEMON=1 runs stateless in-process without spawning daemons",
      },
    ],
  },
];

const isHydrated = ref(false);
const activeId = ref<string>("overview");
const tabRefs = ref<Record<string, HTMLButtonElement | null>>({});

function setTabRef(id: string, el: unknown): void {
  tabRefs.value[id] = el instanceof HTMLButtonElement ? el : null;
}

function selectTab(id: string, moveFocus = false): void {
  activeId.value = id;
  if (moveFocus) {
    tabRefs.value[id]?.focus();
  }
}

function onTabKeydown(event: KeyboardEvent, idx: number): void {
  let next: number | null = null;
  if (event.key === "ArrowRight" || event.key === "ArrowDown") {
    next = (idx + 1) % MECHANISMS.length;
  } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
    next = (idx - 1 + MECHANISMS.length) % MECHANISMS.length;
  } else if (event.key === "Home") {
    next = 0;
  } else if (event.key === "End") {
    next = MECHANISMS.length - 1;
  }
  if (next !== null) {
    event.preventDefault();
    selectTab(MECHANISMS[next].id, true);
  }
}

onMounted(() => {
  isHydrated.value = true;
});
</script>

<template>
  <section class="rg-arch-section" aria-labelledby="rg-arch-heading">
    <div class="rg-section-head">
      <p class="rg-section-eyebrow">SYSTEM ARCHITECTURE &amp; CORE MECHANISMS</p>
      <h2 id="rg-arch-heading" class="rg-section-title">
        Built for real repositories, parallel worktrees, and concurrent agents
      </h2>
      <p class="rg-section-desc">
        Inspect how RemGraph parses code into a deterministic SQLite/FTS5 graph, bridges domain
        language via Terms, guards business behaviors with Flows, isolates branches in Layer-Lens,
        and multiplexes agents through one Shared Daemon.
      </p>
    </div>

    <div class="rg-arch-tablist" role="tablist" aria-label="RemGraph core architecture mechanisms">
      <button
        v-for="(item, idx) in MECHANISMS"
        :id="`rg-arch-tab-${item.id}`"
        :key="item.id"
        :ref="(el) => setTabRef(item.id, el)"
        type="button"
        role="tab"
        class="rg-arch-tab"
        :aria-controls="`rg-arch-panel-${item.id}`"
        :aria-selected="activeId === item.id ? 'true' : 'false'"
        :tabindex="activeId === item.id ? 0 : -1"
        @click="selectTab(item.id, false)"
        @keydown="onTabKeydown($event, idx)">
        <span class="rg-arch-tab-num">{{ item.num }}</span>
        <span class="rg-arch-tab-label">{{ item.label }}</span>
      </button>
    </div>

    <div class="rg-arch-panels">
      <article
        v-for="item in MECHANISMS"
        :id="`rg-arch-panel-${item.id}`"
        :key="item.id"
        role="tabpanel"
        class="rg-arch-panel"
        :aria-labelledby="`rg-arch-tab-${item.id}`"
        :hidden="isHydrated && activeId !== item.id ? 'until-found' : undefined"
        @beforematch="selectTab(item.id, false)">
        <div class="rg-arch-panel-head">
          <div class="rg-arch-panel-copy">
            <div class="rg-arch-title-row">
              <h3 class="rg-arch-panel-title">{{ item.title }}</h3>
              <span class="rg-arch-badge">{{ item.badge }}</span>
            </div>
            <p class="rg-arch-panel-summary">{{ item.summary }}</p>
          </div>
        </div>

        <dl class="rg-arch-facts">
          <div v-for="fact in item.facts" :key="fact.key" class="rg-arch-fact">
            <dt>{{ fact.key }}</dt>
            <dd>{{ fact.value }}</dd>
          </div>
        </dl>

        <figure class="rg-screen-figure rg-arch-figure" data-has-dark="true">
          <img
            class="rg-screen-light"
            :src="item.lightSrc"
            :alt="item.alt"
            loading="lazy"
            decoding="async" />
          <img
            class="rg-screen-dark"
            :src="item.darkSrc"
            :alt="item.alt"
            loading="lazy"
            decoding="async" />
          <figcaption>{{ item.caption }}</figcaption>
        </figure>
      </article>
    </div>
  </section>
</template>
