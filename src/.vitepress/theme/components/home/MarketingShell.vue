<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useData, useRoute } from "vitepress";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { HOME_COPY, type HomeLocale, LOCALE_LINKS, REPO_URL, localizePath } from "./data";

const LOCALE_HREFLANG: Record<HomeLocale, string> = {
  zh: "zh-CN",
  en: "en",
  vi: "vi",
};

const props = withDefaults(
  defineProps<{
    locale?: HomeLocale;
    isHome?: boolean;
    pagePath?: string;
    availableLocales?: ReadonlyArray<HomeLocale>;
    installHref?: string;
  }>(),
  {
    locale: "en",
    isHome: false,
    pagePath: "",
    availableLocales: undefined,
    installHref: "",
  },
);

const { isDark, frontmatter } = useData();
const route = useRoute();

const rootRef = ref<HTMLElement | null>(null);
const navRef = ref<HTMLElement | null>(null);
const isOverDarkBand = ref(false);
const isHydrated = ref(false);
const openMenu = ref<string | null>(null);
const mobileOpen = ref(false);
const dropdownTriggerRefs = new Map<string, HTMLButtonElement>();
let shellGsapCtx: gsap.Context | null = null;

declare const __REM_GRAPH_VERSION__: string | undefined;

const RELEASE_TAG_RE = /^v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/;
const releaseVersion = ref(
  typeof __REM_GRAPH_VERSION__ === "string" && __REM_GRAPH_VERSION__
    ? __REM_GRAPH_VERSION__
    : "latest",
);
const releaseHref = computed(() =>
  releaseVersion.value.startsWith("v")
    ? `${REPO_URL}/releases/tag/${releaseVersion.value}`
    : `${REPO_URL}/releases/latest`,
);

const refreshLatestRelease = async () => {
  try {
    const res = await fetch("/api/latest-release.json", {
      headers: { Accept: "application/json" },
    });
    if (!res.ok) return;
    const data = (await res.json()) as { version?: unknown };
    if (typeof data?.version === "string" && RELEASE_TAG_RE.test(data.version)) {
      releaseVersion.value = data.version;
    }
  } catch {
    // Keep build-time release version when offline or running local VitePress preview.
  }
};

const copy = computed(() => HOME_COPY[props.locale]);
const isDarkClient = computed(() => isHydrated.value && isDark.value);
const isDarkNav = computed(() => isDarkClient.value || isOverDarkBand.value);
const link = (href: string) => localizePath(href, props.locale);

const localeHomeHref = (targetLocale: HomeLocale) =>
  targetLocale === "en" ? "/" : `/${targetLocale}/`;

const normalizeSubpagePath = (rawPath: string): string => {
  const trimmed = rawPath.trim().replace(/\/+$/, "");
  if (!trimmed || trimmed === "/") return "/";
  return trimmed.startsWith("/") ? trimmed : `/${trimmed}`;
};

const localeHref = (targetLocale: HomeLocale) => {
  const seoAlts = frontmatter.value?.seoAlternates as Record<string, string> | undefined;
  const altHref = seoAlts?.[LOCALE_HREFLANG[targetLocale]];
  if (altHref) return altHref;

  if (targetLocale === props.locale) {
    if (props.pagePath) {
      const normalized = normalizeSubpagePath(props.pagePath);
      if (normalized === "/") return localeHomeHref(targetLocale);
      return targetLocale === "en" ? normalized : `/${targetLocale}${normalized}`;
    }
    if (route.path && route.path !== "/") {
      const cleanRoute = route.path.replace(/\/+$/, "");
      if (cleanRoute === `/${targetLocale}`) return localeHomeHref(targetLocale);
      return cleanRoute || "/";
    }
    return localeHomeHref(targetLocale);
  }

  // When the authoritative SEO manifest is present, any locale absent from seoAlternates
  // has no translated peer page; fall back to that locale's home instead of emitting a 404.
  if (seoAlts !== undefined) {
    return localeHomeHref(targetLocale);
  }

  if (!props.pagePath || props.pagePath === "/") return localeHomeHref(targetLocale);
  if (props.availableLocales && !props.availableLocales.includes(targetLocale)) {
    return localeHomeHref(targetLocale);
  }
  const normalized = normalizeSubpagePath(props.pagePath);
  if (normalized === "/") return localeHomeHref(targetLocale);
  return targetLocale === "en" ? normalized : `/${targetLocale}${normalized}`;
};

const resolvedBrandHref = computed(() => (props.isHome ? "#top" : localeHomeHref(props.locale)));
const currentLocaleItem = computed(
  () => LOCALE_LINKS.find((loc) => loc.locale === props.locale) ?? LOCALE_LINKS[0],
);
const resolvedInstallHref = computed(() => {
  if (props.installHref) return props.installHref;
  return link("/download");
});

const setDropdownTrigger = (id: string, el: unknown) => {
  if (el instanceof HTMLButtonElement) dropdownTriggerRefs.set(id, el);
  else dropdownTriggerRefs.delete(id);
};

let closeMenuTimer: ReturnType<typeof setTimeout> | null = null;
let menuOpenedByHover = false;

const cancelCloseMenu = () => {
  if (closeMenuTimer !== null) {
    clearTimeout(closeMenuTimer);
    closeMenuTimer = null;
  }
};

const openMenuOnHover = (id: string) => {
  cancelCloseMenu();
  if (openMenu.value !== id) {
    openMenu.value = id;
    menuOpenedByHover = true;
  }
};

const scheduleCloseMenu = () => {
  cancelCloseMenu();
  closeMenuTimer = setTimeout(() => {
    openMenu.value = null;
    menuOpenedByHover = false;
    closeMenuTimer = null;
  }, 140);
};

const toggleMenuOnClick = (id: string) => {
  cancelCloseMenu();
  if (openMenu.value === id && menuOpenedByHover) {
    menuOpenedByHover = false;
    return;
  }
  openMenu.value = openMenu.value === id ? null : id;
  menuOpenedByHover = false;
};

const closeMenuNow = () => {
  cancelCloseMenu();
  openMenu.value = null;
  menuOpenedByHover = false;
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
    closeMenuNow();
  }
};

const onDocKeydown = (e: KeyboardEvent) => {
  if (e.key !== "Escape") return;
  if (openMenu.value) {
    const prev = openMenu.value;
    closeMenuNow();
    dropdownTriggerRefs.get(prev)?.focus();
  } else if (mobileOpen.value) {
    mobileOpen.value = false;
  }
};

const INTERACTIVE_CARD_SELECTOR =
  "a.rgh-uc-card, a.rgh-trio-card, a.rgh-cs-card, a.rgh-trending-card, a.rgh-uc-rel-card, a.rgh-hub-card, a.rgh-blog-card, details.rgh-prim-faq-item";
const FLUSH_GRID_CARD_SELECTOR = "a.rgh-uc-card, a.rgh-trio-card, a.rgh-cs-card";
const SUBTLE_ITEM_SELECTOR = "details.rgh-prim-faq-item";
const CARD_ICON_SELECTOR = ".rgh-uc-icon, .rgh-icon-box, .rgh-hub-icon-wrap";
const CARD_CTA_SELECTOR =
  ".rgh-inline-link, .rgh-cs-card-cta, .rgh-trending-cta, .rgh-btn-outline, .rgh-btn-orange";

let hoveredCard: HTMLElement | null = null;

const prefersReducedMotion = () =>
  typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const animateCardHover = (card: HTMLElement, entering: boolean) => {
  if (prefersReducedMotion()) return;
  if (card.matches(SUBTLE_ITEM_SELECTOR)) {
    const label = card.querySelector<HTMLElement>(".rgh-prim-faq-q > span:first-child");
    if (entering) {
      gsap.to(card, { y: -1.5, duration: 0.22, ease: "power2.out", overwrite: "auto" });
      if (label) {
        gsap.to(label, { x: 2, duration: 0.22, ease: "power2.out", overwrite: "auto" });
      }
    } else {
      gsap.to(card, {
        y: 0,
        duration: 0.22,
        ease: "power2.out",
        overwrite: "auto",
        clearProps: "transform",
      });
      if (label) {
        gsap.to(label, {
          x: 0,
          duration: 0.22,
          ease: "power2.out",
          overwrite: "auto",
          clearProps: "transform",
        });
      }
    }
    return;
  }

  const isFlush = card.matches(FLUSH_GRID_CARD_SELECTOR);
  const liftTargets = isFlush ? Array.from(card.children) : [card];
  const icon = card.querySelector<HTMLElement>(CARD_ICON_SELECTOR);
  const cta = card.querySelector<HTMLElement>(CARD_CTA_SELECTOR);

  if (entering) {
    gsap.to(liftTargets, {
      y: isFlush ? -3 : -4,
      duration: 0.26,
      ease: "power2.out",
      overwrite: "auto",
    });
    if (icon) {
      gsap.to(icon, {
        scale: 1.08,
        y: -2,
        duration: 0.28,
        ease: "back.out(2)",
        overwrite: "auto",
      });
    }
    if (cta) {
      gsap.to(cta, {
        x: 5,
        duration: 0.24,
        ease: "power2.out",
        overwrite: "auto",
      });
    }
  } else {
    gsap.to(liftTargets, {
      y: 0,
      duration: 0.24,
      ease: "power2.out",
      overwrite: "auto",
      clearProps: "transform",
    });
    if (icon) {
      gsap.to(icon, {
        scale: 1,
        y: 0,
        duration: 0.24,
        ease: "power2.out",
        overwrite: "auto",
        clearProps: "transform",
      });
    }
    if (cta) {
      gsap.to(cta, {
        x: 0,
        duration: 0.22,
        ease: "power2.out",
        overwrite: "auto",
        clearProps: "transform",
      });
    }
  }
};

const onRootMouseOver = (e: MouseEvent) => {
  const target =
    (e.target as HTMLElement | null)?.closest<HTMLElement>(INTERACTIVE_CARD_SELECTOR) ?? null;
  if (target === hoveredCard) return;
  if (hoveredCard) animateCardHover(hoveredCard, false);
  hoveredCard = target;
  if (hoveredCard) animateCardHover(hoveredCard, true);
};

const onRootMouseOut = (e: MouseEvent) => {
  if (!hoveredCard) return;
  const related = e.relatedTarget as Node | null;
  if (related && hoveredCard.contains(related)) return;
  animateCardHover(hoveredCard, false);
  hoveredCard = null;
};

onMounted(() => {
  isHydrated.value = true;
  void refreshLatestRelease();
  checkNavTheme();
  window.addEventListener("scroll", checkNavTheme, { passive: true });
  window.addEventListener("resize", checkNavTheme, { passive: true });
  document.addEventListener("mousedown", onDocClick);
  document.addEventListener("keydown", onDocKeydown);
  rootRef.value?.addEventListener("mouseover", onRootMouseOver);
  rootRef.value?.addEventListener("mouseout", onRootMouseOut);

  if (!props.isHome && rootRef.value) {
    gsap.registerPlugin(ScrollTrigger);
    const rootEl = rootRef.value;
    shellGsapCtx = gsap.context(() => {
      const mm = gsap.matchMedia();
      mm.add("(prefers-reduced-motion: no-preference)", () => {
        const heroItems = rootEl.querySelectorAll(".rgh-prim-hero-copy > *, .rgh-prim-hero-visual");
        if (heroItems.length) {
          gsap.from(heroItems, {
            y: 20,
            opacity: 0,
            duration: 0.6,
            stagger: 0.08,
            ease: "power3.out",
            clearProps: "transform,opacity",
          });
        }

        rootEl.querySelectorAll<HTMLElement>(".rgh-prim-split").forEach((section) => {
          const cols = section.querySelectorAll(".rgh-prim-split-copy, .rgh-prim-split-visual");
          if (!cols.length) return;
          gsap.from(cols, {
            y: 24,
            opacity: 0,
            duration: 0.65,
            stagger: 0.12,
            ease: "power3.out",
            clearProps: "transform,opacity",
            scrollTrigger: { trigger: section, start: "top 85%", once: true },
          });
        });

        rootEl
          .querySelectorAll<HTMLElement>(".rgh-prim-banner-card, .js-reveal-up")
          .forEach((el) => {
            gsap.from(el, {
              y: 24,
              opacity: 0,
              duration: 0.65,
              ease: "power3.out",
              clearProps: "transform,opacity",
              scrollTrigger: { trigger: el, start: "top 86%", once: true },
            });
          });

        rootEl.querySelectorAll<HTMLElement>(".rgh-prim-faq").forEach((section) => {
          const items = section.querySelectorAll(".rgh-prim-faq-item");
          if (!items.length) return;
          gsap.from(items, {
            y: 18,
            opacity: 0,
            duration: 0.5,
            stagger: 0.06,
            ease: "power2.out",
            clearProps: "transform,opacity",
            scrollTrigger: { trigger: section, start: "top 85%", once: true },
          });
        });

        const footerCols = rootEl.querySelectorAll(".rgh-footer-cols > div");
        if (footerCols.length) {
          gsap.from(footerCols, {
            y: 16,
            opacity: 0,
            duration: 0.5,
            stagger: 0.06,
            ease: "power2.out",
            clearProps: "transform,opacity",
            scrollTrigger: { trigger: ".rgh-footer", start: "top 90%", once: true },
          });
        }
      });
    }, rootEl);
  }
});

onUnmounted(() => {
  cancelCloseMenu();
  if (hoveredCard) {
    gsap.killTweensOf(hoveredCard);
    hoveredCard = null;
  }
  rootRef.value?.removeEventListener("mouseover", onRootMouseOver);
  rootRef.value?.removeEventListener("mouseout", onRootMouseOut);
  shellGsapCtx?.revert();
  shellGsapCtx = null;
  window.removeEventListener("scroll", checkNavTheme);
  window.removeEventListener("resize", checkNavTheme);
  document.removeEventListener("mousedown", onDocClick);
  document.removeEventListener("keydown", onDocKeydown);
});

defineExpose({ rootRef });
</script>

<template>
  <div ref="rootRef" class="rgh-root">
    <!-- Top Announcement Bar -->
    <div class="rgh-announcement">
      <a
        class="rgh-announcement-version rgh-mono"
        :href="releaseHref"
        target="_blank"
        rel="noopener noreferrer"
        :aria-label="`RemGraph ${releaseVersion} release notes`"
        >{{ releaseVersion }}</a
      >
      <span class="rgh-announcement-label">{{ copy.announcementLabel }}</span>
      <a :href="link('/layer-lens')">
        {{ copy.announcementLink }}
      </a>
    </div>

    <!-- Floating Sticky Navbar -->
    <div ref="navRef" class="rgh-nav-wrap">
      <header class="rgh-nav" :class="{ 'is-dark': isDarkNav }">
        <div class="rgh-nav-inner">
          <div class="rgh-nav-left">
            <a :href="resolvedBrandHref" :aria-label="copy.nav.homeAria" class="rgh-brand">
              <img src="/rem-graph-logo.svg" alt="" aria-hidden="true" />
              <span class="rgh-brand-text">RemGraph</span>
            </a>

            <nav class="rgh-nav-links" :aria-label="copy.nav.primaryAria">
              <div
                v-for="group in copy.nav.dropdowns"
                :key="group.id"
                class="rgh-nav-item"
                @mouseenter="openMenuOnHover(group.id)"
                @mouseleave="scheduleCloseMenu">
                <button
                  :ref="(el) => setDropdownTrigger(group.id, el)"
                  type="button"
                  class="rgh-nav-btn"
                  :class="{ 'is-open': openMenu === group.id }"
                  aria-haspopup="true"
                  :aria-expanded="openMenu === group.id ? 'true' : 'false'"
                  :aria-controls="`rgh-dd-${group.id}`"
                  @click="toggleMenuOnClick(group.id)">
                  <span>{{ group.label }}</span>
                  <span class="rgh-chevron" aria-hidden="true">▾</span>
                </button>
                <div
                  v-if="openMenu === group.id"
                  :id="`rgh-dd-${group.id}`"
                  class="rgh-dropdown"
                  :class="group.layout === 'wide' ? 'is-wide' : 'is-compact'">
                  <div class="rgh-mega-grid" :class="{ 'is-two-col': group.sections.length > 1 }">
                    <div
                      v-for="(section, sIdx) in group.sections"
                      :key="section.heading ?? sIdx"
                      class="rgh-mega-col">
                      <div v-if="section.heading" class="rgh-mono rgh-mega-heading">
                        {{ section.heading }}
                      </div>
                      <a
                        v-for="item in section.items"
                        :key="item.title"
                        :href="link(item.href)"
                        class="rgh-dropdown-item"
                        @click="closeMenuNow">
                        <div class="rgh-dropdown-title">
                          <span class="rgh-dropdown-title-text">{{ item.title }}</span>
                          <span v-if="item.badge" class="rgh-badge rgh-badge-layers">{{
                            item.badge
                          }}</span>
                        </div>
                        <p class="rgh-dropdown-desc">{{ item.desc }}</p>
                      </a>
                      <a
                        v-if="section.moreLink"
                        :href="link(section.moreLink.href)"
                        class="rgh-mega-more"
                        @click="closeMenuNow">
                        {{ section.moreLink.label }}
                      </a>
                    </div>
                  </div>

                  <div v-if="group.highlight" class="rgh-mega-highlight">
                    <a
                      :href="link(group.highlight.href)"
                      class="rgh-dropdown-item"
                      @click="closeMenuNow">
                      <div class="rgh-dropdown-title">
                        <span class="rgh-dropdown-title-text">{{ group.highlight.title }}</span>
                      </div>
                      <p class="rgh-dropdown-desc">{{ group.highlight.desc }}</p>
                    </a>
                  </div>

                  <div v-if="group.footer" class="rgh-mega-footer">
                    <span v-if="group.footer.label" class="rgh-mono rgh-mega-footer-label">
                      {{ group.footer.label }}
                    </span>
                    <div class="rgh-mega-footer-links">
                      <a
                        v-for="fl in group.footer.links"
                        :key="fl.href"
                        :href="link(fl.href)"
                        class="rgh-mega-footer-link"
                        :class="{ 'is-compare': Boolean(group.footer.label) }"
                        @click="closeMenuNow">
                        {{ fl.label }}
                      </a>
                    </div>
                  </div>
                </div>
              </div>

              <a :href="link('/docs/')" class="rgh-nav-link">{{ copy.nav.docs }}</a>
            </nav>
          </div>

          <div class="rgh-nav-right">
            <div
              class="rgh-nav-item rgh-lang-dropdown"
              @mouseenter="openMenuOnHover('lang')"
              @mouseleave="scheduleCloseMenu">
              <button
                :ref="(el) => setDropdownTrigger('lang', el)"
                type="button"
                class="rgh-lang-trigger"
                :class="{ 'is-open': openMenu === 'lang' }"
                :aria-label="`${currentLocaleItem.short} — ${copy.nav.langAria}`"
                aria-haspopup="true"
                :aria-expanded="openMenu === 'lang' ? 'true' : 'false'"
                aria-controls="rgh-dd-lang"
                @click="toggleMenuOnClick('lang')">
                <span class="rgh-lang-current">{{ currentLocaleItem.short }}</span>
                <span class="rgh-chevron" aria-hidden="true">▾</span>
              </button>
              <nav
                id="rgh-dd-lang"
                class="rgh-lang-menu"
                :class="{ 'is-open': openMenu === 'lang' }"
                :aria-label="copy.nav.langAria">
                <a
                  v-for="loc in LOCALE_LINKS"
                  :key="loc.locale"
                  :href="localeHref(loc.locale)"
                  :hreflang="loc.locale === 'zh' ? 'zh-CN' : loc.locale"
                  :aria-current="loc.locale === props.locale ? 'page' : undefined"
                  class="rgh-lang-option"
                  :class="{ 'is-active': loc.locale === props.locale }"
                  @click="closeMenuNow">
                  <span>{{ loc.label }}</span>
                  <span class="rgh-mono rgh-lang-option-code">{{ loc.short }}</span>
                </a>
              </nav>
            </div>

            <button
              type="button"
              class="rgh-theme-btn"
              :aria-label="isDarkClient ? copy.nav.themeLight : copy.nav.themeDark"
              :title="isDarkClient ? copy.nav.themeLight : copy.nav.themeDark"
              @click="toggleTheme">
              <span aria-hidden="true">{{ isDarkClient ? "☀" : "☾" }}</span>
            </button>

            <a
              :href="REPO_URL"
              target="_blank"
              rel="noopener noreferrer"
              class="rgh-github-link"
              :aria-label="copy.nav.github"
              :title="copy.nav.github">
              <svg
                width="18"
                height="18"
                viewBox="0 0 24 24"
                fill="currentColor"
                aria-hidden="true">
                <path
                  d="M12 1.5C6.2 1.5 1.5 6.2 1.5 12c0 4.64 3.01 8.58 7.18 9.97.53.1.72-.23.72-.51 0-.25-.01-.92-.01-1.8-2.92.63-3.54-1.41-3.54-1.41-.48-1.21-1.17-1.54-1.17-1.54-.95-.65.07-.64.07-.64 1.06.07 1.61 1.09 1.61 1.09.94 1.6 2.46 1.14 3.06.87.09-.68.37-1.14.67-1.4-2.33-.27-4.78-1.17-4.78-5.19 0-1.15.41-2.08 1.08-2.82-.11-.26-.47-1.33.1-2.78 0 0 .88-.28 2.89 1.08a10.03 10.03 0 0 1 5.26 0c2.01-1.36 2.89-1.08 2.89-1.08.57 1.45.21 2.52.1 2.78.67.74 1.08 1.67 1.08 2.82 0 4.03-2.46 4.92-4.8 5.18.38.33.72.97.72 1.95 0 1.41-.01 2.55-.01 2.9 0 .28.19.61.73.51A10.5 10.5 0 0 0 22.5 12C22.5 6.2 17.8 1.5 12 1.5Z" />
              </svg>
            </a>
            <a :href="resolvedInstallHref" class="rgh-download-btn">
              {{ copy.nav.install }}
            </a>
          </div>

          <div class="rgh-mobile-actions">
            <button
              type="button"
              class="rgh-theme-btn"
              :aria-label="isDarkClient ? copy.nav.themeLight : copy.nav.themeDark"
              @click="toggleTheme">
              <span aria-hidden="true">{{ isDarkClient ? "☀" : "☾" }}</span>
            </button>

            <button
              type="button"
              class="rgh-mobile-toggle"
              :aria-label="copy.nav.menuToggleAria"
              :aria-expanded="mobileOpen ? 'true' : 'false'"
              aria-controls="rgh-mobile-drawer"
              @click="mobileOpen = !mobileOpen">
              <span aria-hidden="true">{{ mobileOpen ? "✕" : "☰" }}</span>
            </button>
          </div>
        </div>

        <div v-if="mobileOpen" id="rgh-mobile-drawer" class="rgh-mobile-drawer">
          <div v-for="group in copy.nav.dropdowns" :key="group.id">
            <div class="rgh-mobile-group-title">{{ group.label }}</div>
            <div class="rgh-mobile-links">
              <a
                v-for="item in [
                  ...group.sections.flatMap((s) => s.items),
                  ...(group.highlight ? [group.highlight] : []),
                  ...group.sections.flatMap((s) =>
                    s.moreLink ? [{ title: s.moreLink.label, href: s.moreLink.href }] : [],
                  ),
                ]"
                :key="item.title"
                :href="link(item.href)"
                class="rgh-mobile-link"
                @click="mobileOpen = false">
                {{ item.title }}
              </a>
              <a
                v-for="fl in group.footer?.links ?? []"
                :key="fl.href"
                :href="link(fl.href)"
                class="rgh-mobile-link"
                @click="mobileOpen = false">
                {{ fl.label }}
              </a>
            </div>
          </div>

          <div class="rgh-mobile-footer">
            <nav class="rgh-lang-group" :aria-label="copy.nav.langAria">
              <a
                v-for="loc in LOCALE_LINKS"
                :key="loc.locale"
                :href="localeHref(loc.locale)"
                :aria-current="loc.locale === props.locale ? 'page' : undefined"
                class="rgh-lang-link"
                :class="{ 'is-active': loc.locale === props.locale }"
                @click="mobileOpen = false">
                {{ loc.label }}
              </a>
            </nav>
            <div style="display: flex; gap: 10px; align-items: center">
              <a :href="link('/docs/')" class="rgh-btn-outline" @click="mobileOpen = false">{{
                copy.nav.docs
              }}</a>
              <a :href="resolvedInstallHref" class="rgh-download-btn" @click="mobileOpen = false">{{
                copy.nav.install
              }}</a>
            </div>
          </div>
        </div>
      </header>
    </div>

    <main>
      <slot />
    </main>

    <!-- Footer -->
    <footer data-nav-theme="dark" class="rgh-footer">
      <div class="rgh-container">
        <div class="rgh-footer-grid">
          <div>
            <a :href="resolvedBrandHref" :aria-label="copy.nav.homeAria" class="rgh-footer-brand">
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
                :aria-label="`${s.short} — ${s.label}`"
                :title="s.label"
                class="rgh-mono rgh-social-pill">
                {{ s.short }}
              </a>
            </div>
            <nav class="rgh-footer-locales" :aria-label="copy.nav.langAria">
              <a
                v-for="loc in LOCALE_LINKS"
                :key="loc.locale"
                :href="localeHref(loc.locale)"
                :hreflang="loc.locale === 'zh' ? 'zh-CN' : loc.locale"
                :class="{ 'is-active': loc.locale === props.locale }">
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
                    :rel="item.href.startsWith('/') ? undefined : 'noopener noreferrer'">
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
