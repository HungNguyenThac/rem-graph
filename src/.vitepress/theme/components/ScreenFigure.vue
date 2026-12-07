<script setup lang="ts">
defineProps<{
  src: string;
  dark?: string;
  width?: string | number;
  height?: string | number;
  alt: string;
  caption?: string;
}>();
</script>

<template>
  <figure class="rg-screen-figure" :data-has-dark="dark ? 'true' : 'false'">
    <img
      class="rg-screen-light"
      :src="src"
      :width="width"
      :height="height"
      :alt="alt"
      loading="lazy"
      decoding="async" />
    <img
      v-if="dark"
      class="rg-screen-dark"
      :src="dark"
      :width="width"
      :height="height"
      :alt="alt"
      loading="lazy"
      decoding="async" />
    <figcaption v-if="caption">{{ caption }}</figcaption>
  </figure>
</template>
