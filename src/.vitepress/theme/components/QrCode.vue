<script setup lang="ts">
withDefaults(
  defineProps<{
    src: string;
    alt: string;
    caption?: string;
    size?: string | number;
  }>(),
  {
    size: 180,
  },
);
</script>

<template>
  <figure class="rg-qr-code">
    <div class="rg-qr-plate">
      <img :src="src" :alt="alt" :width="size" :height="size" loading="lazy" decoding="async" />
    </div>
    <figcaption v-if="caption">{{ caption }}</figcaption>
  </figure>
</template>
