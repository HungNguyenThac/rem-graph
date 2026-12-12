<script setup lang="ts">
import { gsap } from "gsap";

export interface FaqItem {
  question: string;
  answer: string;
}

withDefaults(
  defineProps<{
    eyebrow?: string;
    title?: string;
    items: ReadonlyArray<FaqItem>;
    theme?: "light" | "surface" | "dark";
  }>(),
  {
    eyebrow: "",
    title: "",
    theme: "light",
  },
);

const onToggle = (e: Event) => {
  const details = e.currentTarget as HTMLDetailsElement | null;
  if (!details?.open || typeof window === "undefined") return;
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const answer = details.querySelector<HTMLElement>(".rgh-prim-faq-a");
  if (!answer) return;
  gsap.fromTo(
    answer,
    { y: -4, opacity: 0 },
    {
      y: 0,
      opacity: 1,
      duration: 0.24,
      ease: "power2.out",
      overwrite: "auto",
      clearProps: "transform,opacity",
    },
  );
};
</script>

<template>
  <section
    class="rgh-prim-band rgh-prim-faq"
    :class="`is-${theme}`"
    :data-nav-theme="theme === 'dark' ? 'dark' : undefined">
    <div class="rgh-container">
      <div v-if="eyebrow || title" class="rgh-prim-faq-head">
        <div v-if="eyebrow" class="rgh-mono rgh-prim-eyebrow">{{ eyebrow }}</div>
        <h2 v-if="title" class="rgh-prim-h2">{{ title }}</h2>
      </div>
      <div class="rgh-prim-faq-list">
        <details
          v-for="item in items"
          :key="item.question"
          class="rgh-prim-faq-item"
          @toggle="onToggle">
          <summary class="rgh-prim-faq-q">
            <span>{{ item.question }}</span>
            <span class="rgh-prim-faq-icon" aria-hidden="true">+</span>
          </summary>
          <p class="rgh-prim-faq-a">{{ item.answer }}</p>
        </details>
      </div>
    </div>
  </section>
</template>
