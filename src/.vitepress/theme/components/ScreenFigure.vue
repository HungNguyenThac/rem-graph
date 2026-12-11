<script setup lang="ts">
defineProps<{
  src: string;
  dark?: string;
  width?: string | number;
  height?: string | number;
  alt: string;
  caption?: string;
  eager?: boolean;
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
      :loading="eager ? 'eager' : 'lazy'"
      :fetchpriority="eager ? 'high' : undefined"
      decoding="async" />
    <img
      v-if="dark"
      class="rg-screen-dark"
      :src="dark"
      :width="width"
      :height="height"
      :alt="alt"
      :loading="eager ? 'eager' : 'lazy'"
      :fetchpriority="eager ? 'high' : undefined"
      decoding="async" />
    <figcaption v-if="caption">{{ caption }}</figcaption>
  </figure>
</template>
