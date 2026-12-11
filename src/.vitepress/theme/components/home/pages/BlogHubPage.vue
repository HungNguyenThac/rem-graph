<script setup lang="ts">
import { computed, ref } from "vue";
import "../../../resources.css";
import MarketingShell from "../MarketingShell.vue";
import PageHero from "../primitives/PageHero.vue";
import CtaBanner from "../primitives/CtaBanner.vue";
import { type HomeLocale, localizePath } from "../data";
import {
  BLOG_HUB_DATA,
  countBlogCategory,
  filterBlogPosts,
  type BlogHubCopy,
  type BlogPostItem,
} from "./data/blog";

const props = withDefaults(
  defineProps<{
    locale?: HomeLocale;
    data?: Record<HomeLocale, BlogHubCopy>;
    pagePath?: string;
  }>(),
  {
    locale: "en",
    data: () => BLOG_HUB_DATA,
    pagePath: "/blog",
  },
);

const activeCategory = ref<string>("all");

const copy = computed(() => props.data[props.locale]);
const link = (href: string) => localizePath(href, props.locale);

const categoryCount = (catId: string): number =>
  countBlogCategory(copy.value.directory.posts, catId);

const filteredPosts = computed<BlogPostItem[]>(() =>
  filterBlogPosts(copy.value.directory.posts, activeCategory.value),
);

const countSummary = computed(() =>
  copy.value.directory.countTemplate
    .replace("{count}", String(filteredPosts.value.length))
    .replace("{total}", String(copy.value.directory.posts.length)),
);

const selectCategory = (catId: string) => {
  activeCategory.value = catId;
};
</script>

<template>
  <MarketingShell :locale="props.locale" :page-path="props.pagePath">
    <PageHero
      :eyebrow="copy.hero.eyebrow"
      :title="copy.hero.title"
      :subtitle="copy.hero.subtitle"
      :primary-cta="{
        label: copy.hero.primaryCta.label,
        href: link(copy.hero.primaryCta.href),
        external: copy.hero.primaryCta.external,
      }"
      :secondary-cta="{
        label: copy.hero.secondaryCta.label,
        href: link(copy.hero.secondaryCta.href),
        external: copy.hero.secondaryCta.external,
      }"
      theme="dark"
    />

    <!-- Featured Note -->
    <section class="rgh-prim-band is-surface">
      <div class="rgh-container">
        <a
          :href="link(copy.featured.post.href)"
          :target="copy.featured.post.external ? '_blank' : undefined"
          :rel="copy.featured.post.external ? 'noopener noreferrer' : undefined"
          class="rgh-blog-featured js-reveal-up"
        >
          <div class="rgh-blog-featured-media">
            <img
              :src="copy.featured.post.img"
              :alt="copy.featured.post.imgAlt"
              width="640"
              height="360"
              decoding="async"
            />
          </div>
          <div class="rgh-blog-featured-body">
            <div class="rgh-mono rgh-prim-eyebrow">{{ copy.featured.badge }}</div>
            <h2 class="rgh-blog-featured-title">{{ copy.featured.post.title }}</h2>
            <p class="rgh-prim-desc">{{ copy.featured.post.excerpt }}</p>
            <div class="rgh-blog-meta">
              <span class="rgh-mono rgh-hub-metric">{{ copy.featured.post.metric }}</span>
              <span class="rgh-mono rgh-blog-date">{{ copy.featured.post.date }} · {{ copy.featured.post.readTime }}</span>
            </div>
            <span class="rgh-card-link">{{ copy.featured.post.cta }}</span>
          </div>
        </a>
      </div>
    </section>

    <!-- Filterable Article Grid -->
    <section id="articles" class="rgh-prim-band is-light">
      <div class="rgh-container">
        <div class="rgh-sub-sec-head js-reveal-up">
          <div class="rgh-mono rgh-prim-eyebrow">{{ copy.directory.eyebrow }}</div>
          <h2 class="rgh-prim-h2">{{ copy.directory.title }}</h2>
          <p class="rgh-prim-desc">{{ copy.directory.subtitle }}</p>
        </div>

        <div class="rgh-hub-filter-bar js-reveal-up">
          <div
            role="group"
            :aria-label="copy.directory.filterAriaLabel"
            class="rgh-hub-filters"
          >
            <button
              v-for="cat in copy.directory.categories"
              :key="cat.id"
              type="button"
              class="rgh-sub-tab rgh-hub-filter-btn"
              :class="{ 'is-active': activeCategory === cat.id }"
              :aria-pressed="activeCategory === cat.id ? 'true' : 'false'"
              :data-blog-category="cat.id"
              @click="selectCategory(cat.id)"
            >
              <span>{{ cat.label }}</span>
              <span class="rgh-mono rgh-hub-filter-count">{{ categoryCount(cat.id) }}</span>
            </button>
          </div>
          <div class="rgh-mono rgh-hub-count" role="status" aria-live="polite">
            {{ countSummary }}
          </div>
        </div>

        <div class="rgh-sub-grid cols-3 rgh-hub-grid">
          <a
            v-for="post in filteredPosts"
            :key="post.id"
            :href="link(post.href)"
            :target="post.external ? '_blank' : undefined"
            :rel="post.external ? 'noopener noreferrer' : undefined"
            class="rgh-sub-card rgh-hub-card rgh-blog-card"
            :data-blog-id="post.id"
          >
            <div class="rgh-blog-thumb">
              <img
                :src="post.img"
                :alt="post.imgAlt"
                width="480"
                height="270"
                loading="lazy"
                decoding="async"
              />
            </div>
            <div class="rgh-hub-card-top">
              <span class="rgh-sub-card-tag">{{ post.categoryLabel }}</span>
              <span class="rgh-mono rgh-hub-num">{{ post.date }} · {{ post.readTime }}</span>
            </div>
            <h3 class="rgh-sub-card-title">{{ post.title }}</h3>
            <p class="rgh-sub-card-desc">{{ post.excerpt }}</p>
            <div class="rgh-hub-card-foot">
              <span class="rgh-mono rgh-hub-metric">{{ post.metric }}</span>
              <span class="rgh-card-link">{{ post.cta }}</span>
            </div>
          </a>
        </div>
      </div>
    </section>

    <CtaBanner
      :eyebrow="copy.cta.eyebrow"
      :title="copy.cta.title"
      :subtitle="copy.cta.subtitle"
      :primary-cta="{
        label: copy.cta.primaryCta.label,
        href: link(copy.cta.primaryCta.href),
      }"
      :secondary-cta="{
        label: copy.cta.secondaryCta.label,
        href: link(copy.cta.secondaryCta.href),
      }"
      theme="dark"
    />
  </MarketingShell>
</template>
