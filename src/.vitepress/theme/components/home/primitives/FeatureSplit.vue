<script setup lang="ts">
import type { CtaLink } from "./PageHero.vue";

withDefaults(
  defineProps<{
    eyebrow?: string;
    title: string;
    description?: string;
    bullets?: ReadonlyArray<string>;
    cta?: CtaLink;
    reverse?: boolean;
    theme?: "light" | "surface" | "dark";
  }>(),
  {
    eyebrow: "",
    description: "",
    bullets: () => [],
    cta: undefined,
    reverse: false,
    theme: "light",
  },
);
</script>

<template>
  <section
    class="rgh-prim-band rgh-prim-split"
    :class="`is-${theme}`"
    :data-nav-theme="theme === 'dark' ? 'dark' : undefined"
  >
    <div class="rgh-container">
      <div class="rgh-prim-split-grid" :class="{ 'is-reverse': reverse }">
        <div class="rgh-prim-split-copy">
          <div v-if="eyebrow" class="rgh-mono rgh-prim-eyebrow">{{ eyebrow }}</div>
          <h2 class="rgh-prim-h2">{{ title }}</h2>
          <p v-if="description" class="rgh-prim-desc">{{ description }}</p>
          <ul v-if="bullets.length" class="rgh-prim-bullets">
            <li v-for="item in bullets" :key="item">{{ item }}</li>
          </ul>
          <slot />
          <div v-if="cta" class="rgh-prim-cta-wrap">
            <a
              :href="cta.href"
              :target="cta.external ? '_blank' : undefined"
              :rel="cta.external ? 'noopener noreferrer' : undefined"
              class="rgh-btn-outline"
            >
              {{ cta.label }}
            </a>
          </div>
        </div>

        <div class="rgh-prim-split-visual">
          <slot name="visual" />
        </div>
      </div>
    </div>
  </section>
</template>
