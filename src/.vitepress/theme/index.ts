import { defineAsyncComponent } from "vue";
import DefaultTheme from "vitepress/theme";
import type { Theme } from "vitepress";
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "./custom.css";
import "./home.css";
import "./primitives.css";
import ScreenFigure from "./components/ScreenFigure.vue";
import StatusTag from "./components/StatusTag.vue";
import QrCode from "./components/QrCode.vue";
import HomePage from "./components/home/HomePage.vue";
import MarketingShell from "./components/home/MarketingShell.vue";
import PageHero from "./components/home/primitives/PageHero.vue";
import FeatureSplit from "./components/home/primitives/FeatureSplit.vue";
import CtaBanner from "./components/home/primitives/CtaBanner.vue";
import FaqAccordion from "./components/home/primitives/FaqAccordion.vue";
import FlowDiagram from "./components/home/primitives/FlowDiagram.vue";

const DownloadPage = defineAsyncComponent(() => import("./components/home/pages/DownloadPage.vue"));
const ProductPage = defineAsyncComponent(() => import("./components/home/pages/ProductPage.vue"));
const UseCasePage = defineAsyncComponent(() => import("./components/home/pages/UseCasePage.vue"));
const UseCasesListPage = defineAsyncComponent(
  () => import("./components/home/pages/UseCasesListPage.vue"),
);
const ComparePage = defineAsyncComponent(() => import("./components/home/pages/ComparePage.vue"));
const BenchmarksPage = defineAsyncComponent(
  () => import("./components/home/pages/BenchmarksPage.vue"),
);
const BlogHubPage = defineAsyncComponent(() => import("./components/home/pages/BlogHubPage.vue"));
const ContactPage = defineAsyncComponent(() => import("./components/home/pages/ContactPage.vue"));

const theme: Theme = {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    if (typeof window !== "undefined") {
      window.addEventListener("vite:preloadError", () => {
        const key = "rgh-chunk-reloaded";
        if (sessionStorage.getItem(key) !== window.location.pathname) {
          sessionStorage.setItem(key, window.location.pathname);
          window.location.reload();
        }
      });
    }
    app.component("ScreenFigure", ScreenFigure);
    app.component("StatusTag", StatusTag);
    app.component("QrCode", QrCode);
    app.component("HomePage", HomePage);
    app.component("MarketingShell", MarketingShell);
    app.component("PageHero", PageHero);
    app.component("FeatureSplit", FeatureSplit);
    app.component("CtaBanner", CtaBanner);
    app.component("FaqAccordion", FaqAccordion);
    app.component("FlowDiagram", FlowDiagram);
    app.component("DownloadPage", DownloadPage);
    app.component("ProductPage", ProductPage);
    app.component("UseCasePage", UseCasePage);
    app.component("UseCasesListPage", UseCasesListPage);
    app.component("ComparePage", ComparePage);
    app.component("BenchmarksPage", BenchmarksPage);
    app.component("BlogHubPage", BlogHubPage);
    app.component("ContactPage", ContactPage);
  },
};

export default theme;
