<script setup lang="ts">
import type { CtaLink } from "./PageHero.vue";

withDefaults(
  defineProps<{
    eyebrow?: string;
    title: string;
    subtitle?: string;
    primaryCta?: CtaLink;
    secondaryCta?: CtaLink;
    theme?: "dark" | "light" | "surface";
  }>(),
  {
    eyebrow: "",
    subtitle: "",
    primaryCta: undefined,
    secondaryCta: undefined,
    theme: "dark",
  },
);
</script>

<template>
  <section
    class="rgh-prim-band rgh-prim-banner"
    :class="`is-${theme}`"
    :data-nav-theme="theme === 'dark' ? 'dark' : undefined"
  >
    <div class="rgh-container">
      <div class="rgh-prim-banner-card">
        <div v-if="eyebrow" class="rgh-mono rgh-prim-eyebrow">{{ eyebrow }}</div>
        <h2 class="rgh-prim-h2">{{ title }}</h2>
        <p v-if="subtitle" class="rgh-prim-desc">{{ subtitle }}</p>
        <div v-if="primaryCta || secondaryCta" class="rgh-btn-row rgh-prim-banner-actions">
          <a
            v-if="primaryCta"
            :href="primaryCta.href"
            :target="primaryCta.external ? '_blank' : undefined"
            :rel="primaryCta.external ? 'noopener noreferrer' : undefined"
            class="rgh-btn-gradient"
          >
            {{ primaryCta.label }}
          </a>
          <a
            v-if="secondaryCta"
            :href="secondaryCta.href"
            :target="secondaryCta.external ? '_blank' : undefined"
            :rel="secondaryCta.external ? 'noopener noreferrer' : undefined"
            class="rgh-btn-outline"
          >
            {{ secondaryCta.label }}
          </a>
        </div>
      </div>
    </div>
  </section>
</template>
