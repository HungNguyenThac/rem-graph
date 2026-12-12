import type { HomeLocale } from "../data";
import type { FaqItem } from "../primitives/FaqAccordion.vue";
import type { BandTheme, ProductCta, ProductSplitSection, ProductVisual } from "./product-types";

export type ComparePageSlug =
  | "compare/grep-lsp"
  | "compare/vector-rag"
  | "compare/cloud-indexers"
  | "compare/scip";

export type CompareStatus = "yes" | "partial" | "no";

export interface CompareMatrixCell {
  status: CompareStatus;
  summary: string;
  detail?: string;
}

export interface CompareMatrixRow {
  criterion: string;
  criterionHint?: string;
  remgraph: CompareMatrixCell;
  alternative: CompareMatrixCell;
}

export interface CompareMatrixSection {
  eyebrow: string;
  title: string;
  description: string;
  scrollHint: string;
  criterionColLabel: string;
  remgraphColLabel: string;
  alternativeColLabel: string;
  rows: CompareMatrixRow[];
  footnote?: string;
}

export interface CompareAdoptionStep {
  num: string;
  title: string;
  description: string;
  codeTitle: string;
  code: string;
}

export interface CompareAdoptionSection {
  eyebrow: string;
  title: string;
  description: string;
  theme: BandTheme;
  steps: CompareAdoptionStep[];
}

export interface CompareRelatedItem {
  tag: string;
  title: string;
  desc: string;
  cta: string;
  href: string;
}

export interface ComparePageCopy {
  slug: ComparePageSlug;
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
  matrix: CompareMatrixSection;
  splits: ProductSplitSection[];
  adoption: CompareAdoptionSection;
  related: {
    eyebrow: string;
    title: string;
    items: CompareRelatedItem[];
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

export type LocalizedComparePage = Record<HomeLocale, ComparePageCopy>;
