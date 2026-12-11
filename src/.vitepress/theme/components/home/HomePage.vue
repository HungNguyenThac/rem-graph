<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { useData } from "vitepress";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import HeroGraphCanvases from "./HeroGraphCanvases.vue";
import HomeWorkloads from "./HomeWorkloads.vue";
import {
  ECOSYSTEM_ROW_1,
  ECOSYSTEM_ROW_2,
  HOME_COPY,
  type HomeLocale,
  LOCALE_LINKS,
  REPO_URL,
  localizePath,
} from "./data";

const props = withDefaults(
  defineProps<{
    locale?: HomeLocale;
  }>(),
  {
    locale: "en",
  },
);

const { isDark } = useData();

const rootRef = ref<HTMLElement | null>(null);
const quoteBodyRef = ref<HTMLElement | null>(null);
const navRef = ref<HTMLElement | null>(null);
const trackRef = ref<HTMLElement | null>(null);
const isOverDarkBand = ref(false);
const openMenu = ref<string | null>(null);
const mobileOpen = ref(false);
const activeCaseIdx = ref(0);
const copiedId = ref<string | null>(null);
const liveAnnouncement = ref("");
const dropdownTriggerRefs = new Map<string, HTMLButtonElement>();
const caseTabRefs = ref<Array<HTMLButtonElement | null>>([]);

let homeGsapCtx: gsap.Context | null = null;
let copyTimer: ReturnType<typeof setTimeout> | null = null;

const copy = computed(() => HOME_COPY[props.locale]);
const activeCase = computed(() => copy.value.benchmarks.items[activeCaseIdx.value]);
const isDarkNav = computed(() => isDark.value || isOverDarkBand.value);
const link = (href: string) => localizePath(href, props.locale);

const setDropdownTrigger = (id: string, el: unknown) => {
  if (el instanceof HTMLButtonElement) dropdownTriggerRefs.set(id, el);
  else dropdownTriggerRefs.delete(id);
};

const setCaseTabRef = (el: unknown, idx: number) => {
  caseTabRefs.value[idx] = el instanceof HTMLButtonElement ? el : null;
};

const toggleTheme = () => {
  isDark.value = !isDark.value;
};

const checkNavTheme = () => {
  const darkSections = document.querySelectorAll<HTMLElement>('[data-nav-theme="dark"]');
  let overDark = false;
  darkSections.forEach((sec) => {
    const r = sec.getBoundingClientRect();
    if (r.top <= 52 && r.bottom >= 52) overDark = true;
  });
  isOverDarkBand.value = overDark;
};

const onDocClick = (e: MouseEvent) => {
  if (navRef.value && !navRef.value.contains(e.target as Node)) {
    openMenu.value = null;
  }
};

const onDocKeydown = (e: KeyboardEvent) => {
  if (e.key !== "Escape") return;
  if (openMenu.value) {
    const prev = openMenu.value;
    openMenu.value = null;
    dropdownTriggerRefs.get(prev)?.focus();
  } else if (mobileOpen.value) {
    mobileOpen.value = false;
  }
};

const onCaseTabKeydown = (e: KeyboardEvent, idx: number) => {
  const len = copy.value.benchmarks.items.length;
  let nextIdx: number | null = null;
  if (e.key === "ArrowRight") nextIdx = (idx + 1) % len;
  else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + len) % len;
  else if (e.key === "Home") nextIdx = 0;
  else if (e.key === "End") nextIdx = len - 1;
  if (nextIdx !== null) {
    e.preventDefault();
    activeCaseIdx.value = nextIdx;
    caseTabRefs.value[nextIdx]?.focus();
  }
};

const handleCopy = async (id: string, cmd: string) => {
  try {
    await navigator.clipboard.writeText(cmd);
    copiedId.value = id;
    liveAnnouncement.value = copy.value.developers.copiedAnnouncement;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      if (copiedId.value === id) copiedId.value = null;
      liveAnnouncement.value = "";
      copyTimer = null;
    }, 2000);
  } catch {
    // Ignore clipboard restrictions
  }
};

const scrollCarousel = (dir: -1 | 1) => {
  trackRef.value?.scrollBy({ left: dir * 396, behavior: "smooth" });
};

watch(activeCaseIdx, async () => {
  await nextTick();
  if (!quoteBodyRef.value) return;
  if (typeof window === "undefined") return;
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const runTween = () => {
    if (!quoteBodyRef.value) return;
    gsap.fromTo(
      quoteBodyRef.value,
      { y: 10, autoAlpha: 0 },
      { y: 0, opacity: 1, duration: 0.35, ease: "power2.out", overwrite: true },
    );
  };
  if (homeGsapCtx) homeGsapCtx.add(runTween);
  else runTween();
});

onMounted(() => {
  checkNavTheme();
  window.addEventListener("scroll", checkNavTheme, { passive: true });
  window.addEventListener("resize", checkNavTheme, { passive: true });
  document.addEventListener("mousedown", onDocClick);
  document.addEventListener("keydown", onDocKeydown);

  gsap.registerPlugin(ScrollTrigger);
  if (rootRef.value) {
    homeGsapCtx = gsap.context(() => {
      const mm = gsap.matchMedia();
      mm.add("(prefers-reduced-motion: no-preference)", () => {
        gsap.from(".rgh-hero-copy > *", {
          y: 22,
          opacity: 0,
          duration: 0.65,
          stagger: 0.08,
          ease: "power3.out",
          clearProps: "transform,opacity",
        });

        gsap.utils.toArray<HTMLElement>(".js-reveal-up, .rgh-sec-header").forEach((el) => {
          gsap.from(el, {
            y: 24,
            opacity: 0,
            duration: 0.65,
            ease: "power3.out",
            clearProps: "transform,opacity",
            scrollTrigger: {
              trigger: el,
              start: "top 86%",
              once: true,
            },
          });
        });

        gsap.from(".rgh-trio-card", {
          y: 28,
          opacity: 0,
          duration: 0.65,
          stagger: 0.11,
          ease: "power3.out",
          clearProps: "transform,opacity",
          scrollTrigger: {
            trigger: ".rgh-trio-grid",
            start: "top 84%",
            once: true,
          },
        });

        gsap.from(".js-reveal-panel", {
          y: 26,
          opacity: 0,
          duration: 0.7,
          ease: "power3.out",
          clearProps: "transform,opacity",
          scrollTrigger: {
            trigger: ".js-reveal-panel",
            start: "top 85%",
            once: true,
          },
        });

        gsap.from(".js-metric-item", {
          y: 20,
          opacity: 0,
          duration: 0.55,
          stagger: 0.09,
          ease: "power2.out",
          clearProps: "transform,opacity",
          scrollTrigger: {
            trigger: ".js-reveal-metrics",
            start: "top 86%",
            once: true,
          },
        });

        gsap.from(".rgh-uc-card", {
          y: 24,
          opacity: 0,
          duration: 0.55,
          stagger: 0.07,
          ease: "power3.out",
          clearProps: "transform,opacity",
          scrollTrigger: {
            trigger: ".rgh-uc-grid",
            start: "top 84%",
            once: true,
          },
        });

        gsap.from(".rgh-compare-wrap", {
          y: 26,
          opacity: 0,
          duration: 0.65,
          ease: "power3.out",
          clearProps: "transform,opacity",
          scrollTrigger: {
            trigger: ".rgh-compare-wrap",
            start: "top 86%",
            once: true,
          },
        });

        gsap.from(".rgh-cs-box", {
          y: 28,
          opacity: 0,
          duration: 0.7,
          ease: "power3.out",
          clearProps: "transform,opacity",
          scrollTrigger: {
            trigger: ".rgh-cs-box",
            start: "top 84%",
            once: true,
          },
        });

        gsap.from(".rgh-dev-grid > *", {
          y: 24,
          opacity: 0,
          duration: 0.65,
          stagger: 0.14,
          ease: "power3.out",
          clearProps: "transform,opacity",
          scrollTrigger: {
            trigger: ".rgh-dev-grid",
            start: "top 84%",
            once: true,
          },
        });

        gsap.from(".rgh-trending-card", {
          x: 24,
          opacity: 0,
          duration: 0.55,
          stagger: 0.07,
          ease: "power3.out",
          clearProps: "transform,opacity",
          scrollTrigger: {
            trigger: ".rgh-trending-track",
            start: "top 86%",
            once: true,
          },
        });

        gsap.from(".rgh-footer-cols > div", {
          y: 16,
          opacity: 0,
          duration: 0.5,
          stagger: 0.06,
          ease: "power2.out",
          clearProps: "transform,opacity",
          scrollTrigger: {
            trigger: ".rgh-footer",
            start: "top 90%",
            once: true,
          },
        });
      });
    }, rootRef.value);
  }
});

onUnmounted(() => {
  if (copyTimer) clearTimeout(copyTimer);
  copyTimer = null;
  homeGsapCtx?.revert();
  homeGsapCtx = null;
  window.removeEventListener("scroll", checkNavTheme);
  window.removeEventListener("resize", checkNavTheme);
  document.removeEventListener("mousedown", onDocClick);
  document.removeEventListener("keydown", onDocKeydown);
});
</script>

<template>
  <div ref="rootRef" class="rgh-root">
    <!-- Top Announcement Bar -->
    <div class="rgh-announcement">
      <span class="rgh-announcement-label">{{ copy.announcementLabel }}</span>
      <a :href="link('/docs/guide/keeping-current')">
        {{ copy.announcementLink }}
      </a>
    </div>

    <!-- Floating Sticky Navbar -->
    <div ref="navRef" class="rgh-nav-wrap">
      <header class="rgh-nav" :class="{ 'is-dark': isDarkNav }">
        <div class="rgh-nav-inner">
          <div class="rgh-nav-left">
            <a href="#top" :aria-label="copy.nav.homeAria" class="rgh-brand">
              <img src="/rem-graph-logo.svg" alt="" aria-hidden="true" />
              <span class="rgh-brand-text">RemGraph</span>
            </a>

            <nav class="rgh-nav-links" :aria-label="copy.nav.primaryAria">
              <div v-for="group in copy.nav.dropdowns.slice(0, 3)" :key="group.id" class="rgh-nav-item">
                <button
                  :ref="(el) => setDropdownTrigger(group.id, el)"
                  type="button"
                  class="rgh-nav-btn"
                  aria-haspopup="true"
                  :aria-expanded="openMenu === group.id ? 'true' : 'false'"
                  :aria-controls="`rgh-dd-${group.id}`"
                  @click="openMenu = openMenu === group.id ? null : group.id"
                >
                  <span>{{ group.label }}</span>
                  <span class="rgh-chevron" aria-hidden="true">▾</span>
                </button>
                <div v-if="openMenu === group.id" :id="`rgh-dd-${group.id}`" class="rgh-dropdown">
                  <a
                    v-for="item in group.items"
                    :key="item.title"
                    :href="link(item.href)"
                    class="rgh-dropdown-item"
                    @click="openMenu = null"
                  >
                    <div class="rgh-dropdown-title">
                      <span>{{ item.title }}</span>
                      <span v-if="item.badge" class="rgh-badge rgh-badge-layers">{{ item.badge }}</span>
                    </div>
                    <p class="rgh-dropdown-desc">{{ item.desc }}</p>
                  </a>
                </div>
              </div>

              <a href="/en/docs/dev/benchmark-results" class="rgh-nav-link">{{ copy.nav.benchmarks }}</a>

              <div v-for="group in copy.nav.dropdowns.slice(3)" :key="group.id" class="rgh-nav-item">
                <button
                  :ref="(el) => setDropdownTrigger(group.id, el)"
                  type="button"
                  class="rgh-nav-btn"
                  aria-haspopup="true"
                  :aria-expanded="openMenu === group.id ? 'true' : 'false'"
                  :aria-controls="`rgh-dd-${group.id}`"
                  @click="openMenu = openMenu === group.id ? null : group.id"
                >
                  <span>{{ group.label }}</span>
                  <span class="rgh-chevron" aria-hidden="true">▾</span>
                </button>
                <div v-if="openMenu === group.id" :id="`rgh-dd-${group.id}`" class="rgh-dropdown">
                  <a
                    v-for="item in group.items"
                    :key="item.title"
                    :href="link(item.href)"
                    class="rgh-dropdown-item"
                    @click="openMenu = null"
                  >
                    <div class="rgh-dropdown-title">
                      <span>{{ item.title }}</span>
                      <span v-if="item.badge" class="rgh-badge rgh-badge-layers">{{ item.badge }}</span>
                    </div>
                    <p class="rgh-dropdown-desc">{{ item.desc }}</p>
                  </a>
                </div>
              </div>

              <a :href="link('/docs/')" class="rgh-nav-link">{{ copy.nav.docs }}</a>
            </nav>
          </div>

          <div class="rgh-nav-right">
            <nav class="rgh-lang-group" :aria-label="copy.nav.langAria">
              <a
                v-for="loc in LOCALE_LINKS"
                :key="loc.locale"
                :href="loc.href"
                :hreflang="loc.locale === 'zh' ? 'zh-CN' : loc.locale"
                :aria-current="loc.locale === props.locale ? 'page' : undefined"
                class="rgh-lang-link"
                :class="{ 'is-active': loc.locale === props.locale }"
              >
                {{ loc.short }}
              </a>
            </nav>

            <button
              type="button"
              class="rgh-theme-btn"
              :aria-label="isDark ? copy.nav.themeLight : copy.nav.themeDark"
              :title="isDark ? copy.nav.themeLight : copy.nav.themeDark"
              @click="toggleTheme"
            >
              <span aria-hidden="true">{{ isDark ? "☀" : "☾" }}</span>
            </button>

            <a
              :href="REPO_URL"
              target="_blank"
              rel="noopener noreferrer"
              class="rgh-github-link"
            >
              {{ copy.nav.github }}
            </a>
            <a href="#install" class="rgh-download-btn">
              {{ copy.nav.install }}
            </a>
          </div>

          <div class="rgh-mobile-actions">
            <button
              type="button"
              class="rgh-theme-btn"
              :aria-label="isDark ? copy.nav.themeLight : copy.nav.themeDark"
              @click="toggleTheme"
            >
              <span aria-hidden="true">{{ isDark ? "☀" : "☾" }}</span>
            </button>

            <button
              type="button"
              class="rgh-mobile-toggle"
              :aria-label="copy.nav.menuToggleAria"
              :aria-expanded="mobileOpen ? 'true' : 'false'"
              aria-controls="rgh-mobile-drawer"
              @click="mobileOpen = !mobileOpen"
            >
              <span aria-hidden="true">{{ mobileOpen ? "✕" : "☰" }}</span>
            </button>
          </div>
        </div>

        <div v-if="mobileOpen" id="rgh-mobile-drawer" class="rgh-mobile-drawer">
          <div v-for="group in copy.nav.dropdowns" :key="group.id">
            <div class="rgh-mobile-group-title">{{ group.label }}</div>
            <div class="rgh-mobile-links">
              <a
                v-for="item in group.items"
                :key="item.title"
                :href="link(item.href)"
                class="rgh-mobile-link"
                @click="mobileOpen = false"
              >
                {{ item.title }}
              </a>
            </div>
          </div>

          <div class="rgh-mobile-footer">
            <nav class="rgh-lang-group" :aria-label="copy.nav.langAria">
              <a
                v-for="loc in LOCALE_LINKS"
                :key="loc.locale"
                :href="loc.href"
                :aria-current="loc.locale === props.locale ? 'page' : undefined"
                class="rgh-lang-link"
                :class="{ 'is-active': loc.locale === props.locale }"
                @click="mobileOpen = false"
              >
                {{ loc.label }}
              </a>
            </nav>
            <div style="display: flex; gap: 10px; align-items: center">
              <a :href="link('/docs/')" class="rgh-btn-outline" @click="mobileOpen = false">{{ copy.nav.docs }}</a>
              <a href="#install" class="rgh-download-btn" @click="mobileOpen = false">{{ copy.nav.install }}</a>
            </div>
          </div>
        </div>
      </header>
    </div>

    <main>
      <!-- 1. Hero Section -->
      <section id="top" class="rgh-hero">
        <HeroGraphCanvases />

        <div class="rgh-container rgh-hero-inner">
          <div class="rgh-hero-copy">
            <div class="rgh-pill-light">
              <span class="rgh-pill-dot" aria-hidden="true" />
              <span>{{ copy.hero.pill }}</span>
            </div>

            <h1 class="rgh-h1">
              {{ copy.hero.h1Lines[0] }}<br />
              {{ copy.hero.h1Lines[1] }}<br />
              {{ copy.hero.h1Lines[2] }}
            </h1>

            <p class="rgh-hero-sub">
              {{ copy.hero.subtitle }}
            </p>

            <div class="rgh-btn-row">
              <a href="#install" class="rgh-btn-gradient">
                {{ copy.hero.installCta }}
              </a>
              <a :href="link('/docs/')" class="rgh-btn-outline">
                {{ copy.hero.docsCta }}
              </a>
            </div>
          </div>

          <!-- Works With / Languages Marquee -->
          <div class="rgh-trusted">
            <div class="rgh-trusted-label">{{ copy.hero.marqueeLabel }}</div>
            <div class="rgh-marquee-mask">
              <div class="rgh-marquee-track rgh-marquee-left">
                <span
                  v-for="(item, idx) in [...ECOSYSTEM_ROW_1, ...ECOSYSTEM_ROW_1]"
                  :key="`e1-${idx}`"
                  class="rgh-chip"
                  :aria-hidden="idx >= ECOSYSTEM_ROW_1.length ? 'true' : undefined"
                >
                  {{ item }}
                </span>
              </div>
              <div class="rgh-marquee-track rgh-marquee-right">
                <span
                  v-for="(item, idx) in [...ECOSYSTEM_ROW_2, ...ECOSYSTEM_ROW_2]"
                  :key="`e2-${idx}`"
                  class="rgh-chip rgh-chip-alt"
                  :aria-hidden="idx >= ECOSYSTEM_ROW_2.length ? 'true' : undefined"
                >
                  {{ item }}
                </span>
              </div>
            </div>
          </div>
        </div>
      </section>

      <!-- 2. Product Trio Section -->
      <section class="rgh-trio-sec">
        <div class="rgh-container">
          <div class="rgh-sec-header">
            <h2 class="rgh-h2">{{ copy.trio.heading }}</h2>
            <p class="rgh-sub">{{ copy.trio.sub }}</p>
          </div>

          <div class="rgh-trio-grid">
            <div
              v-for="item in copy.trio.items"
              :key="item.title"
              class="rgh-trio-card"
              :class="{ 'is-accent': item.ctaStyle === 'orange' }"
            >
              <div>
                <div class="rgh-icon-box">
                  <img :src="item.icon" alt="" aria-hidden="true" />
                </div>
                <div class="rgh-eyebrow" :class="`rgh-eyebrow-${item.eyebrowTone}`">
                  {{ item.eyebrow }}
                </div>
                <div class="rgh-trio-title-row">
                  <h3 class="rgh-trio-title">{{ item.title }}</h3>
                  <span
                    v-if="item.badge"
                    class="rgh-badge"
                    :class="item.badge === 'LAYERS' ? 'rgh-badge-layers' : 'rgh-badge-ui'"
                  >
                    {{ item.badge }}
                  </span>
                </div>
                <p class="rgh-trio-desc">{{ item.description }}</p>
              </div>
              <div>
                <a
                  :href="link(item.href)"
                  :class="item.ctaStyle === 'orange' ? 'rgh-btn-orange' : 'rgh-btn-outline'"
                >
                  {{ item.cta }}
                </a>
              </div>
            </div>
          </div>
        </div>
      </section>

      <!-- 3. Dark 4-Tab Core Workflows Section -->
      <HomeWorkloads :locale="props.locale" />

      <!-- 4. Engineering Workflows Grid + Comparison Card -->
      <section class="rgh-analytics-sec">
        <div class="rgh-container">
          <div class="rgh-sec-header">
            <div class="rgh-pill-light">
              <span class="rgh-pill-dot" aria-hidden="true" />
              <span>{{ copy.workflows.pill }}</span>
            </div>
            <h2 class="rgh-h2 rgh-h2-spaced">{{ copy.workflows.heading }}</h2>
            <p class="rgh-sub">
              {{ copy.workflows.subLine1 }}<br />
              {{ copy.workflows.subLine2 }}
            </p>
          </div>

          <div class="rgh-browse-row">
            <a :href="link('/docs/')" class="rgh-inline-link">
              {{ copy.workflows.browseDocs }}
            </a>
          </div>

          <div class="rgh-uc-grid">
            <div v-for="uc in copy.workflows.items" :key="uc.num" class="rgh-uc-card">
              <div>
                <img :src="uc.icon" alt="" aria-hidden="true" class="rgh-uc-icon" />
                <div class="rgh-mono rgh-uc-num">{{ uc.num }}</div>
                <h3 class="rgh-uc-title">{{ uc.title }}</h3>
                <p class="rgh-uc-desc">{{ uc.desc }}</p>
              </div>
              <div class="rgh-uc-foot">
                <a :href="link(uc.href)" class="rgh-inline-link">
                  {{ copy.workflows.readGuide }}
                </a>
              </div>
            </div>
          </div>

          <!-- Viewer UI Callout -->
          <div class="rgh-viewer-callout js-reveal-up">
            <div class="rgh-viewer-callout-left">
              <div class="rgh-icon-box">
                <img src="/icons/viewer-ui.svg" alt="" aria-hidden="true" />
              </div>
              <div>
                <div class="rgh-viewer-callout-title">{{ copy.workflows.viewerTitle }}</div>
                <p class="rgh-viewer-callout-desc">{{ copy.workflows.viewerDesc }}</p>
              </div>
            </div>
            <a :href="link('/docs/guide/viewer')" class="rgh-btn-orange">
              {{ copy.workflows.viewerCta }}
            </a>
          </div>

          <!-- Comparison Gradient Card -->
          <div class="rgh-compare-wrap">
            <div class="rgh-compare-inner">
              <div class="rgh-compare-bar" />
              <div class="rgh-compare-top">
                <div>
                  <h3 class="rgh-compare-title">{{ copy.workflows.compareTitle }}</h3>
                  <p class="rgh-compare-desc">{{ copy.workflows.compareDesc }}</p>
                </div>
                <a href="/en/docs/dev/benchmark-results" class="rgh-btn-dark-solid">
                  {{ copy.workflows.compareCta }}
                </a>
              </div>
              <div class="rgh-compare-bottom">
                <span class="rgh-mono rgh-compare-label">{{ copy.workflows.compareLabel }}</span>
                <a
                  v-for="cmp in copy.workflows.compareLinks"
                  :key="cmp.label"
                  :href="link(cmp.href)"
                  class="rgh-compare-link"
                >
                  {{ cmp.label }} →
                </a>
              </div>
            </div>
          </div>
        </div>
      </section>

      <!-- 5. Verified Benchmarks & Reproducible Proofs -->
      <section class="rgh-cs-sec">
        <div class="rgh-container">
          <div class="rgh-mono rgh-cs-pill js-reveal-up">{{ copy.benchmarks.pill }}</div>
          <h2 class="rgh-cs-heading js-reveal-up">{{ copy.benchmarks.heading }}</h2>

          <div class="rgh-cs-box">
            <div class="rgh-cs-dark">
              <div role="tablist" :aria-label="copy.benchmarks.tablistLabel" class="rgh-cs-tabs">
                <button
                  v-for="(cs, idx) in copy.benchmarks.items"
                  :id="`rgh-cs-tab-${cs.id}`"
                  :key="cs.id"
                  :ref="(el) => setCaseTabRef(el, idx)"
                  role="tab"
                  type="button"
                  :aria-selected="idx === activeCaseIdx ? 'true' : 'false'"
                  aria-controls="rgh-cs-panel"
                  :tabindex="idx === activeCaseIdx ? 0 : -1"
                  class="rgh-cs-tab"
                  :class="{ 'is-active': idx === activeCaseIdx }"
                  @click="activeCaseIdx = idx"
                  @keydown="onCaseTabKeydown($event, idx)"
                >
                  {{ cs.tab }}
                </button>
              </div>

              <div
                id="rgh-cs-panel"
                ref="quoteBodyRef"
                role="tabpanel"
                :aria-labelledby="`rgh-cs-tab-${activeCase.id}`"
                tabindex="0"
                class="rgh-cs-body"
              >
                <div class="rgh-cs-quote-wrap">
                  <blockquote class="rgh-cs-quote">
                    {{ activeCase.quoteBefore }}<span class="rgh-cs-quote-hi">{{ activeCase.quoteHighlight }}</span>{{ activeCase.quoteAfter }}
                  </blockquote>
                  <div class="rgh-cs-meta">
                    <div class="rgh-cs-author">{{ activeCase.author }}</div>
                    <div class="rgh-cs-org">{{ activeCase.org }}</div>
                  </div>
                </div>

                <div class="rgh-cs-stat-circle">
                  <div class="rgh-cs-stat-val">{{ activeCase.badgeText }}</div>
                  <div class="rgh-mono rgh-cs-stat-sub">{{ activeCase.badgeSub }}</div>
                </div>
              </div>
            </div>

            <div class="rgh-cs-cards">
              <a
                v-for="(cs, idx) in copy.benchmarks.items"
                :key="cs.id"
                :href="link(cs.href)"
                class="rgh-cs-card"
                @mouseenter="activeCaseIdx = idx"
                @focus="activeCaseIdx = idx"
              >
                <div>
                  <div class="rgh-mono rgh-cs-card-cat">{{ cs.category }}</div>
                  <h3 class="rgh-cs-card-title">{{ cs.cardTitle }}</h3>
                </div>
                <div class="rgh-cs-card-cta">{{ copy.benchmarks.readWalkthrough }}</div>
              </a>
            </div>
          </div>
        </div>
      </section>

      <!-- 6. For Developers (Install) + 7. Deep Dives Carousel -->
      <div id="install" data-nav-theme="dark" class="rgh-dev-band">
        <section class="rgh-dev-sec">
          <div class="rgh-container">
            <div class="rgh-dev-grid">
              <div>
                <div class="rgh-mono rgh-dev-pill">{{ copy.developers.pill }}</div>
                <h2 class="rgh-dev-heading">{{ copy.developers.heading }}</h2>
                <p class="rgh-dev-desc">{{ copy.developers.desc }}</p>
                <div class="rgh-btn-row">
                  <a :href="link('/docs/guide/install')" class="rgh-btn-orange-grad">
                    {{ copy.developers.installGuideCta }}
                  </a>
                  <a :href="link('/docs/')" class="rgh-btn-dark-ghost">
                    {{ copy.developers.docsCta }}
                  </a>
                </div>
              </div>

              <div class="rgh-install-card">
                <div class="rgh-install-inner">
                  <div v-for="snippet in copy.developers.snippets" :key="snippet.id">
                    <div class="rgh-snippet-label">{{ snippet.label }}</div>
                    <div class="rgh-code-box">
                      <code>{{ snippet.cmd }}</code>
                      <button
                        type="button"
                        :aria-label="`${copy.developers.copyPrefix} ${snippet.label}`"
                        class="rgh-copy-btn"
                        @click="handleCopy(snippet.id, snippet.cmd)"
                      >
                        <span aria-hidden="true">{{ copiedId === snippet.id ? "✓" : "⧉" }}</span>
                      </button>
                    </div>
                  </div>
                  <span role="status" aria-live="polite" class="rgh-sr-only">{{ liveAnnouncement }}</span>
                </div>
              </div>
            </div>
          </div>
        </section>

        <!-- Guides & Architecture Carousel -->
        <section class="rgh-trending-sec">
          <div class="rgh-container rgh-trending-head js-reveal-up">
            <div class="rgh-mono rgh-trending-pill">{{ copy.deepDives.pill }}</div>
            <h2 class="rgh-trending-h2">{{ copy.deepDives.heading }}</h2>
          </div>

          <div ref="trackRef" class="rgh-trending-track">
            <a
              v-for="item in copy.deepDives.items"
              :key="item.title"
              :href="link(item.href)"
              class="rgh-trending-card"
            >
              <div>
                <div class="rgh-trending-media">
                  <img :src="item.img" :alt="item.title" loading="lazy" />
                </div>
                <div class="rgh-trending-body">
                  <span class="rgh-mono rgh-trending-tag">{{ item.type }}</span>
                  <h3 class="rgh-trending-title">{{ item.title }}</h3>
                </div>
              </div>
              <div class="rgh-trending-cta">{{ item.cta }} →</div>
            </a>
          </div>

          <div class="rgh-carousel-nav">
            <button
              type="button"
              :aria-label="copy.deepDives.scrollLeftAria"
              class="rgh-carousel-btn"
              @click="scrollCarousel(-1)"
            >
              <span aria-hidden="true">←</span>
            </button>
            <button
              type="button"
              :aria-label="copy.deepDives.scrollRightAria"
              class="rgh-carousel-btn"
              @click="scrollCarousel(1)"
            >
              <span aria-hidden="true">→</span>
            </button>
          </div>
        </section>
      </div>
    </main>

    <!-- 8. Footer -->
    <footer data-nav-theme="dark" class="rgh-footer">
      <div class="rgh-container">
        <div class="rgh-footer-grid">
          <div>
            <a href="#top" :aria-label="copy.nav.homeAria" class="rgh-footer-brand">
              <img src="/rem-graph-logo.svg" alt="" aria-hidden="true" />
              <span class="rgh-footer-brand-text">RemGraph</span>
            </a>
            <p class="rgh-footer-tagline">{{ copy.footer.tagline }}</p>
            <div class="rgh-footer-socials">
              <a
                v-for="s in copy.footer.socials"
                :key="s.label"
                :href="link(s.href)"
                :target="s.href.startsWith('/') ? undefined : '_blank'"
                :rel="s.href.startsWith('/') ? undefined : 'noopener noreferrer'"
                :aria-label="s.label"
                class="rgh-mono rgh-social-pill"
              >
                {{ s.short }}
              </a>
            </div>
            <nav class="rgh-footer-locales" :aria-label="copy.nav.langAria">
              <a
                v-for="loc in LOCALE_LINKS"
                :key="loc.locale"
                :href="loc.href"
                :hreflang="loc.locale === 'zh' ? 'zh-CN' : loc.locale"
                :class="{ 'is-active': loc.locale === props.locale }"
              >
                {{ loc.label }}
              </a>
            </nav>
          </div>

          <div class="rgh-footer-cols">
            <div v-for="col in copy.footer.columns" :key="col.heading">
              <h2 class="rgh-footer-heading">{{ col.heading }}</h2>
              <ul class="rgh-footer-list">
                <li v-for="item in col.links" :key="item.label">
                  <a
                    :href="link(item.href)"
                    :target="item.href.startsWith('/') ? undefined : '_blank'"
                    :rel="item.href.startsWith('/') ? undefined : 'noopener noreferrer'"
                  >
                    {{ item.label }}
                  </a>
                </li>
              </ul>
            </div>
          </div>
        </div>

        <div class="rgh-footer-bottom">
          <span>{{ copy.footer.copyright }}</span>
          <a :href="link('/docs/privacy')">{{ copy.footer.privacyLink }}</a>
        </div>
      </div>
    </footer>
  </div>
</template>
