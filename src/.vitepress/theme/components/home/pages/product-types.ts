import type { HomeLocale } from "../data";
import type { FaqItem } from "../primitives/FaqAccordion.vue";
import type { FlowDiagramKind } from "../primitives/FlowDiagram.vue";

export type ProductPageSlug =
  | "engine"
  | "layer-lens"
  | "viewer"
  | "tools"
  | "hooks"
  | "search"
  | "ai-platform"
  | "enterprise"
  | "support";

export type BandTheme = "light" | "surface" | "dark";

export interface ProductCta {
  label: string;
  href: string;
  external?: boolean;
}

export interface ProductImageVisual {
  kind: "image";
  lightSrc: string;
  darkSrc: string;
  width: number;
  height: number;
  alt: string;
  caption?: string;
}

export interface ProductFlowVisual {
  kind: "flow";
  diagram: FlowDiagramKind;
  alt: string;
  caption?: string;
}

export interface ProductCodeVisual {
  kind: "code";
  blocks: Array<{ id: string; title: string; code: string }>;
  note?: string;
}

export interface ProductTableCell {
  text?: string;
  code?: string;
  strong?: boolean;
}

export interface ProductTableVisual {
  kind: "table";
  columns: string[];
  rows: ProductTableCell[][];
  note?: string;
}

export type ProductVisual =
  | ProductImageVisual
  | ProductFlowVisual
  | ProductCodeVisual
  | ProductTableVisual;

export interface ProductSplitSection {
  eyebrow?: string;
  title: string;
  description: string;
  bullets?: string[];
  pills?: string[];
  cta?: ProductCta;
  reverse?: boolean;
  theme: BandTheme;
  visual: ProductVisual;
}

export interface ProductCardsSection {
  eyebrow: string;
  title: string;
  description?: string;
  theme: BandTheme;
  cols: 2 | 3;
  items: Array<{ tag: string; title: string; desc: string }>;
}

export interface ProductPageCopy {
  slug: ProductPageSlug;
  hero: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryCta: ProductCta;
    secondaryCta: ProductCta;
    theme: BandTheme;
    visual?: ProductVisual;
  };
  stats: Array<{ value: string; label: string }>;
  splits: ProductSplitSection[];
  cards?: ProductCardsSection;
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

export type LocalizedProductPage = Record<HomeLocale, ProductPageCopy>;
export type LocalizedProductMap<K extends ProductPageSlug> = Record<K, LocalizedProductPage>;
