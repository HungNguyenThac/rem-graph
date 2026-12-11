import type { HomeLocale } from "../data";
import type { FaqItem } from "../primitives/FaqAccordion.vue";
import type {
  BandTheme,
  ProductCardsSection,
  ProductCta,
  ProductSplitSection,
  ProductVisual,
} from "./product-types";

export type UseCasePageSlug =
  | "graphrag"
  | "ai-memory"
  | "agentic-ai"
  | "knowledge-graph"
  | "risk-and-dead-code"
  | "architecture-exploration"
  | "execution-flow-tracing";

export interface UseCaseCompareColumn {
  badge: string;
  title: string;
  tone: "muted" | "accent";
  points: string[];
}

export interface UseCaseComparisonSection {
  eyebrow: string;
  title: string;
  description: string;
  theme: BandTheme;
  left: UseCaseCompareColumn;
  right: UseCaseCompareColumn;
}

export interface UseCaseRelatedLink {
  tag: string;
  title: string;
  desc: string;
  cta: string;
  href: string;
}

export interface UseCasePageCopy {
  slug: UseCasePageSlug;
  hero: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryCta: ProductCta;
    secondaryCta: ProductCta;
    theme: BandTheme;
    visual: ProductVisual;
  };
  stats: Array<{ value: string; label: string }>;
  comparison: UseCaseComparisonSection;
  splits: ProductSplitSection[];
  cards: ProductCardsSection;
  related: {
    eyebrow: string;
    title: string;
    allCta: string;
    allHref?: string;
    items: UseCaseRelatedLink[];
  };
  faq: {
    eyebrow: string;
    title: string;
    items: FaqItem[];
  };
  cta: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryCta: ProductCta;
    secondaryCta: ProductCta;
  };
}

export type LocalizedUseCasePage = Record<HomeLocale, UseCasePageCopy>;
