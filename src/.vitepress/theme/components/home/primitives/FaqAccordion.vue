<script setup lang="ts">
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
</script>

<template>
  <section
    class="rgh-prim-band rgh-prim-faq"
    :class="`is-${theme}`"
    :data-nav-theme="theme === 'dark' ? 'dark' : undefined"
  >
    <div class="rgh-container">
      <div v-if="eyebrow || title" class="rgh-prim-faq-head">
        <div v-if="eyebrow" class="rgh-mono rgh-prim-eyebrow">{{ eyebrow }}</div>
        <h2 v-if="title" class="rgh-prim-h2">{{ title }}</h2>
      </div>
      <div class="rgh-prim-faq-list">
        <details v-for="item in items" :key="item.question" class="rgh-prim-faq-item">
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
