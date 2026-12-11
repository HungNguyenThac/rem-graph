import DefaultTheme from "vitepress/theme";
import type { Theme } from "vitepress";
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "./custom.css";
import "./home.css";
import ScreenFigure from "./components/ScreenFigure.vue";
import StatusTag from "./components/StatusTag.vue";
import QrCode from "./components/QrCode.vue";
import HomePage from "./components/home/HomePage.vue";
import MarketingShell from "./components/home/MarketingShell.vue";

const theme: Theme = {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component("ScreenFigure", ScreenFigure);
    app.component("StatusTag", StatusTag);
    app.component("QrCode", QrCode);
    app.component("HomePage", HomePage);
    app.component("MarketingShell", MarketingShell);
  },
};

export default theme;
