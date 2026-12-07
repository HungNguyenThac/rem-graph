import DefaultTheme from "vitepress/theme";
import type { Theme } from "vitepress";
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "./custom.css";
import "./hero-demo.css";
import "./layer-lens.css";
import ScreenFigure from "./components/ScreenFigure.vue";
import StatusTag from "./components/StatusTag.vue";
import QrCode from "./components/QrCode.vue";
import LayerLensCompare from "./components/LayerLensCompare.vue";

const theme: Theme = {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component("ScreenFigure", ScreenFigure);
    app.component("StatusTag", StatusTag);
    app.component("QrCode", QrCode);
    app.component("LayerLensCompare", LayerLensCompare);
  },
};

export default theme;
