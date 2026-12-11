<script setup lang="ts">
import { useSlots } from "vue";

export interface CtaLink {
  label: string;
  href: string;
  external?: boolean;
}

withDefaults(
  defineProps<{
    eyebrow?: string;
    title: string;
    subtitle?: string;
    primaryCta?: CtaLink;
    secondaryCta?: CtaLink;
    theme?: "light" | "surface" | "dark";
    align?: "left" | "center";
  }>(),
  {
    eyebrow: "",
    subtitle: "",
    primaryCta: undefined,
    secondaryCta: undefined,
    theme: "light",
    align: "left",
  },
);

const slots = useSlots();
</script>

<template>
  <section
    class="rgh-prim-band rgh-prim-hero"
    :class="[`is-${theme}`, { 'is-center': align === 'center' }]"
    :data-nav-theme="theme === 'dark' ? 'dark' : undefined"
  >
    <div class="rgh-container">
      <div class="rgh-prim-hero-grid" :class="{ 'has-visual': Boolean(slots.visual) && align !== 'center' }">
        <div class="rgh-prim-hero-copy">
          <div v-if="eyebrow" class="rgh-pill-light rgh-prim-pill">
            <span class="rgh-pill-dot" aria-hidden="true" />
            <span>{{ eyebrow }}</span>
          </div>
          <h1 class="rgh-h1 rgh-prim-h1">{{ title }}</h1>
          <p v-if="subtitle" class="rgh-hero-sub rgh-prim-sub">{{ subtitle }}</p>
          <div v-if="primaryCta || secondaryCta" class="rgh-btn-row">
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
          <slot />
        </div>

        <div v-if="slots.visual" class="rgh-prim-hero-visual">
          <slot name="visual" />
        </div>
      </div>
    </div>
  </section>
</template>
