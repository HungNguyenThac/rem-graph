import { IsometricDemoEngine } from "./engine";
import type { DemoHudState, DemoTheme } from "./engine";

type WorkerInboundMessage =
  | {
      type: "init";
      canvas: OffscreenCanvas;
      theme: DemoTheme;
      width: number;
      height: number;
      dpr: number;
      autoplay: boolean;
    }
  | { type: "play" }
  | { type: "pause" }
  | { type: "jump"; index: number }
  | { type: "theme"; theme: DemoTheme }
  | { type: "resize"; width: number; height: number; dpr: number }
  | { type: "dispose" };

type WorkerOutboundMessage = { type: "ready" } | { type: "hud"; state: DemoHudState };

let engine: IsometricDemoEngine | null = null;

function post(msg: WorkerOutboundMessage): void {
  self.postMessage(msg);
}

self.addEventListener("message", (event: MessageEvent<WorkerInboundMessage>) => {
  const msg = event.data;
  switch (msg.type) {
    case "init":
      engine?.dispose();
      engine = new IsometricDemoEngine(msg.canvas, {
        theme: msg.theme,
        width: msg.width,
        height: msg.height,
        dpr: msg.dpr,
        onHudChange: (state) => post({ type: "hud", state }),
      });
      engine.renderOnce();
      post({ type: "ready" });
      if (msg.autoplay) {
        engine.start();
      }
      break;
    case "play":
      engine?.start();
      break;
    case "pause":
      engine?.pause();
      break;
    case "jump":
      engine?.jumpToShot(msg.index);
      break;
    case "theme":
      engine?.setTheme(msg.theme);
      break;
    case "resize":
      engine?.resize(msg.width, msg.height, msg.dpr);
      break;
    case "dispose":
      engine?.dispose();
      engine = null;
      break;
  }
});
