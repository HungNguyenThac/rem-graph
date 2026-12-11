<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useData, useRoute } from "vitepress";
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import {
  HOME_COPY,
  type HomeLocale,
  LOCALE_LINKS,
  REPO_URL,
  localizePath,
} from "./data";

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

const copy = computed(() => HOME_COPY[props.locale]);
const isDarkClient = computed(() => isHydrated.value && isDark.value);
const isDarkNav = computed(() => isDarkClient.value || isOverDarkBand.value);
const link = (href: string) => localizePath(href, props.locale);

const localeHomeHref = (targetLocale: HomeLocale) => (targetLocale === "zh" ? "/" : `/${targetLocale}/`);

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
      return targetLocale === "zh" ? normalized : `/${targetLocale}${normalized}`;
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
  return targetLocale === "zh" ? normalized : `/${targetLocale}${normalized}`;
};

const resolvedBrandHref = computed(() => (props.isHome ? "#top" : localeHomeHref(props.locale)));
const resolvedInstallHref = computed(() => {
  if (props.installHref) return props.installHref;
  return link("/download");
});

const setDropdownTrigger = (id: string, el: unknown) => {
  if (el instanceof HTMLButtonElement) dropdownTriggerRefs.set(id, el);
  else dropdownTriggerRefs.delete(id);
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

onMounted(() => {
  isHydrated.value = true;
  checkNavTheme();
  window.addEventListener("scroll", checkNavTheme, { passive: true });
  window.addEventListener("resize", checkNavTheme, { passive: true });
  document.addEventListener("mousedown", onDocClick);
  document.addEventListener("keydown", onDocKeydown);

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

        rootEl.querySelectorAll<HTMLElement>(".rgh-prim-banner-card, .js-reveal-up").forEach((el) => {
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
            <a :href="resolvedBrandHref" :aria-label="copy.nav.homeAria" class="rgh-brand">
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
                :href="localeHref(loc.locale)"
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
              :aria-label="isDarkClient ? copy.nav.themeLight : copy.nav.themeDark"
              :title="isDarkClient ? copy.nav.themeLight : copy.nav.themeDark"
              @click="toggleTheme"
            >
              <span aria-hidden="true">{{ isDarkClient ? "☀" : "☾" }}</span>
            </button>

            <a
              :href="REPO_URL"
              target="_blank"
              rel="noopener noreferrer"
              class="rgh-github-link"
            >
              {{ copy.nav.github }}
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
              @click="toggleTheme"
            >
              <span aria-hidden="true">{{ isDarkClient ? "☀" : "☾" }}</span>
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
                :href="localeHref(loc.locale)"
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
              <a :href="resolvedInstallHref" class="rgh-download-btn" @click="mobileOpen = false">{{ copy.nav.install }}</a>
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
                :href="localeHref(loc.locale)"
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
