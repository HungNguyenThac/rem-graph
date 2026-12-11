<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import "../../../resources.css";
import MarketingShell from "../MarketingShell.vue";
import PageHero from "../primitives/PageHero.vue";
import CtaBanner from "../primitives/CtaBanner.vue";
import { type HomeLocale, localizePath } from "../data";
import {
  CONTACT_PAGE_DATA,
  buildGitHubIssueHref,
  validateContactForm,
  type ContactFormValues,
} from "./data/contact-us";

const props = withDefaults(
  defineProps<{
    locale?: HomeLocale;
  }>(),
  {
    locale: "en",
  },
);

const copy = computed(() => CONTACT_PAGE_DATA[props.locale]);
const link = (href: string) => localizePath(href, props.locale);

const form = reactive<ContactFormValues>({
  name: "",
  email: "",
  organization: "",
  topic: "",
  message: "",
});

const errors = ref<Partial<Record<keyof ContactFormValues, string>>>({});
const submitted = ref(false);
const issueHref = ref("");
const isSecurityTopic = computed(() => form.topic.trim() === "security-disclosure");

const handleSubmit = () => {
  const result = validateContactForm(form, copy.value.form.validation);
  errors.value = result.errors;
  if (!result.valid) {
    submitted.value = false;
    return;
  }
  issueHref.value = buildGitHubIssueHref(form);
  submitted.value = true;
};

const handleReset = () => {
  submitted.value = false;
  errors.value = {};
};
</script>

<template>
  <MarketingShell :locale="props.locale" page-path="/contact-us">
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

    <!-- Contact Form + Community Channels -->
    <section class="rgh-prim-band is-light">
      <div class="rgh-container">
        <div class="rgh-contact-grid">
          <div class="rgh-contact-panel js-reveal-up">
            <div class="rgh-mono rgh-prim-eyebrow">{{ copy.form.eyebrow }}</div>
            <h2 class="rgh-prim-h2">{{ copy.form.title }}</h2>
            <p class="rgh-prim-desc">{{ copy.form.subtitle }}</p>

            <div
              v-if="submitted"
              class="rgh-contact-success"
              role="status"
              aria-live="polite"
              data-contact-status="success"
            >
              <h3 class="rgh-sub-card-title">{{ copy.form.successTitle }}</h3>
              <p class="rgh-sub-card-desc">
                {{ isSecurityTopic ? copy.form.successSecurityBody : copy.form.successBody }}
              </p>
              <div class="rgh-contact-success-actions">
                <a
                  :href="issueHref"
                  target="_blank"
                  rel="noopener noreferrer"
                  class="rgh-btn rgh-btn-orange"
                >
                  {{ isSecurityTopic ? copy.form.successSecurityCta : copy.form.successIssueCta }}
                </a>
                <button
                  type="button"
                  class="rgh-btn rgh-btn-outline"
                  @click="handleReset"
                >
                  {{ copy.form.resetCta }}
                </button>
              </div>
            </div>

            <form
              v-else
              class="rgh-contact-form"
              novalidate
              @submit.prevent="handleSubmit"
            >
              <div class="rgh-contact-field">
                <label class="rgh-contact-label" for="rgh-contact-name">
                  {{ copy.form.nameLabel }}
                </label>
                <input
                  id="rgh-contact-name"
                  v-model="form.name"
                  type="text"
                  name="name"
                  autocomplete="name"
                  class="rgh-contact-input"
                  :placeholder="copy.form.namePlaceholder"
                  :aria-invalid="errors.name ? 'true' : 'false'"
                  :aria-describedby="errors.name ? 'rgh-contact-name-err' : undefined"
                  required
                />
                <p
                  v-if="errors.name"
                  id="rgh-contact-name-err"
                  class="rgh-contact-error"
                  role="alert"
                >
                  {{ errors.name }}
                </p>
              </div>

              <div class="rgh-contact-field">
                <label class="rgh-contact-label" for="rgh-contact-email">
                  {{ copy.form.emailLabel }}
                </label>
                <input
                  id="rgh-contact-email"
                  v-model="form.email"
                  type="email"
                  name="email"
                  autocomplete="email"
                  class="rgh-contact-input"
                  :placeholder="copy.form.emailPlaceholder"
                  :aria-invalid="errors.email ? 'true' : 'false'"
                  :aria-describedby="errors.email ? 'rgh-contact-email-err' : undefined"
                  required
                />
                <p
                  v-if="errors.email"
                  id="rgh-contact-email-err"
                  class="rgh-contact-error"
                  role="alert"
                >
                  {{ errors.email }}
                </p>
              </div>

              <div class="rgh-contact-field">
                <label class="rgh-contact-label" for="rgh-contact-org">
                  {{ copy.form.orgLabel }}
                </label>
                <input
                  id="rgh-contact-org"
                  v-model="form.organization"
                  type="text"
                  name="organization"
                  autocomplete="organization"
                  class="rgh-contact-input"
                  :placeholder="copy.form.orgPlaceholder"
                />
              </div>

              <div class="rgh-contact-field">
                <label class="rgh-contact-label" for="rgh-contact-topic">
                  {{ copy.form.topicLabel }}
                </label>
                <select
                  id="rgh-contact-topic"
                  v-model="form.topic"
                  name="topic"
                  class="rgh-contact-input"
                  :aria-invalid="errors.topic ? 'true' : 'false'"
                  :aria-describedby="errors.topic ? 'rgh-contact-topic-err' : undefined"
                  required
                >
                  <option value="">{{ copy.form.topicPlaceholder }}</option>
                  <option
                    v-for="item in copy.form.topics"
                    :key="item.value"
                    :value="item.value"
                  >
                    {{ item.label }}
                  </option>
                </select>
                <p
                  v-if="errors.topic"
                  id="rgh-contact-topic-err"
                  class="rgh-contact-error"
                  role="alert"
                >
                  {{ errors.topic }}
                </p>
              </div>

              <div class="rgh-contact-field">
                <label class="rgh-contact-label" for="rgh-contact-message">
                  {{ copy.form.messageLabel }}
                </label>
                <textarea
                  id="rgh-contact-message"
                  v-model="form.message"
                  name="message"
                  rows="5"
                  class="rgh-contact-input rgh-contact-textarea"
                  :placeholder="copy.form.messagePlaceholder"
                  :aria-invalid="errors.message ? 'true' : 'false'"
                  :aria-describedby="errors.message ? 'rgh-contact-message-err' : undefined"
                  required
                />
                <p
                  v-if="errors.message"
                  id="rgh-contact-message-err"
                  class="rgh-contact-error"
                  role="alert"
                >
                  {{ errors.message }}
                </p>
              </div>

              <button type="submit" class="rgh-btn rgh-btn-orange rgh-contact-submit">
                {{ copy.form.submitLabel }}
              </button>
              <p class="rgh-contact-note">{{ copy.form.staticNote }}</p>
            </form>
          </div>

          <div class="rgh-contact-channels js-reveal-up">
            <div class="rgh-mono rgh-prim-eyebrow">{{ copy.channels.eyebrow }}</div>
            <h2 class="rgh-prim-h2">{{ copy.channels.title }}</h2>
            <p class="rgh-prim-desc">{{ copy.channels.subtitle }}</p>
            <div class="rgh-contact-channel-list">
              <a
                v-for="ch in copy.channels.items"
                :key="ch.title"
                :href="link(ch.href)"
                :target="ch.external ? '_blank' : undefined"
                :rel="ch.external ? 'noopener noreferrer' : undefined"
                class="rgh-sub-card rgh-hub-card"
              >
                <div class="rgh-sub-card-tag">{{ ch.tag }}</div>
                <h3 class="rgh-sub-card-title">{{ ch.title }}</h3>
                <p class="rgh-sub-card-desc">{{ ch.desc }}</p>
                <span class="rgh-card-link">{{ ch.cta }}</span>
              </a>
            </div>
          </div>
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
