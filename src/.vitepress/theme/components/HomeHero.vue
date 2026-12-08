<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import HeroIsometricDemo from "./HeroIsometricDemo.vue";

type InstallPlatform = "unix" | "windows" | "cargo";

const props = withDefaults(
  defineProps<{
    locale?: "en" | "zh" | "vi";
    installAnchor: string;
    installGuideHref: string;
    docsHref: string;
    cliHref?: string;
    mcpHref?: string;
    eyebrow?: string;
    tagline: string;
    subtitle: string;
    installCta: string;
    docsCta: string;
    installGuideLabel: string;
    cliLabel: string;
    mcpLabel: string;
  }>(),
  {
    locale: "en",
    cliHref: "/en/docs/reference/cli",
    mcpHref: "/en/docs/reference/mcp",
    eyebrow: "LOCAL-FIRST CODE GRAPH · RUST · SQLITE/FTS5 · CLI + MCP",
  },
);

const INSTALL_COMMANDS: Record<InstallPlatform, { label: string; command: string; note: string }> =
  {
    unix: {
      label: "macOS / Linux",
      command:
        "curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh",
      note: "Downloads release binary and verifies SHA-256",
    },
    windows: {
      label: "Windows",
      command:
        "irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex",
      note: "PowerShell 5.1+ · verifies SHA-256",
    },
    cargo: {
      label: "Cargo",
      command:
        "cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs",
      note: "Builds from source with locked dependencies",
    },
  };

const PLATFORMS: readonly InstallPlatform[] = ["unix", "windows", "cargo"];
const activePlatform = ref<InstallPlatform>("unix");
const tabRefs = ref<Partial<Record<InstallPlatform, HTMLButtonElement | null>>>({});
const copied = ref(false);
let copyTimer: ReturnType<typeof setTimeout> | null = null;

const currentInstall = computed(() => INSTALL_COMMANDS[activePlatform.value]);

function setTabRef(plat: InstallPlatform, el: unknown): void {
  tabRefs.value[plat] = el instanceof HTMLButtonElement ? el : null;
}

function selectPlatform(plat: InstallPlatform, moveFocus = false): void {
  activePlatform.value = plat;
  if (moveFocus) {
    tabRefs.value[plat]?.focus();
  }
}

function onTabKeydown(event: KeyboardEvent, idx: number): void {
  let next: number | null = null;
  if (event.key === "ArrowRight") {
    next = (idx + 1) % PLATFORMS.length;
  } else if (event.key === "ArrowLeft") {
    next = (idx - 1 + PLATFORMS.length) % PLATFORMS.length;
  } else if (event.key === "Home") {
    next = 0;
  } else if (event.key === "End") {
    next = PLATFORMS.length - 1;
  }
  if (next !== null) {
    event.preventDefault();
    selectPlatform(PLATFORMS[next], true);
  }
}

async function copyCommand(): Promise<void> {
  if (typeof navigator === "undefined" || !navigator.clipboard) return;
  try {
    await navigator.clipboard.writeText(currentInstall.value.command);
    copied.value = true;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copied.value = false;
    }, 1800);
  } catch {
    // Ignore clipboard permission errors
  }
}

onBeforeUnmount(() => {
  if (copyTimer) clearTimeout(copyTimer);
});
</script>

<template>
  <section class="rg-hero-section" :data-locale="props.locale">
    <div class="rg-hero-top">
      <div class="rg-hero-copy">
        <p class="rg-hero-eyebrow">{{ props.eyebrow }}</p>
        <h1 class="rg-hero-title">RemGraph</h1>
        <p class="rg-hero-tagline">{{ props.tagline }}</p>
        <p class="rg-hero-subtitle">{{ props.subtitle }}</p>

        <div class="rg-hero-actions">
          <a class="rg-btn-primary" :href="props.installAnchor">{{ props.installCta }}</a>
          <a class="rg-btn-secondary" :href="props.docsHref">{{ props.docsCta }}</a>
          <div class="rg-hero-quicklinks">
            <a :href="props.installGuideHref">{{ props.installGuideLabel }}</a>
            <span aria-hidden="true">·</span>
            <a :href="props.cliHref">{{ props.cliLabel }}</a>
            <span aria-hidden="true">·</span>
            <a :href="props.mcpHref">{{ props.mcpLabel }}</a>
          </div>
        </div>
      </div>

      <div class="rg-hero-install-box" aria-label="Quick install command">
        <div class="rg-hero-install-bar">
          <div class="rg-hero-install-tabs" role="tablist" aria-label="Install platform">
            <button
              v-for="(plat, idx) in PLATFORMS"
              :id="`rg-hero-install-tab-${plat}`"
              :key="plat"
              :ref="(el) => setTabRef(plat, el)"
              type="button"
              role="tab"
              class="rg-hero-install-tab"
              :aria-controls="`rg-hero-install-panel-${plat}`"
              :aria-selected="activePlatform === plat ? 'true' : 'false'"
              :tabindex="activePlatform === plat ? 0 : -1"
              @click="selectPlatform(plat, false)"
              @keydown="onTabKeydown($event, idx)">
              {{ INSTALL_COMMANDS[plat].label }}
            </button>
          </div>
          <span class="rg-hero-install-note">{{ currentInstall.note }}</span>
        </div>

        <div
          v-for="plat in PLATFORMS"
          :id="`rg-hero-install-panel-${plat}`"
          :key="plat"
          role="tabpanel"
          class="rg-hero-cmd-row"
          :aria-labelledby="`rg-hero-install-tab-${plat}`"
          :hidden="activePlatform !== plat ? true : undefined">
          <code class="rg-hero-cmd-code">
            <span class="rg-hero-cmd-prompt" aria-hidden="true">$</span>
            <span>{{ INSTALL_COMMANDS[plat].command }}</span>
          </code>
          <button type="button" class="rg-hero-copy-btn" @click="copyCommand">
            {{ copied ? "Copied" : "Copy" }}
          </button>
        </div>
      </div>
    </div>

    <div class="rg-hero-demo-wrap">
      <HeroIsometricDemo />
    </div>
  </section>
</template>
