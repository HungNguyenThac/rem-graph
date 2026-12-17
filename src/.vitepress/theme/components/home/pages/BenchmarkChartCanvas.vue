<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from "vue";
import {
  BarController,
  BarElement,
  CategoryScale,
  Chart,
  Filler,
  Legend,
  LinearScale,
  LineController,
  LineElement,
  PointElement,
  Tooltip,
  type ChartConfiguration,
  type Plugin,
} from "chart.js";

Chart.register(
  BarController,
  BarElement,
  LineController,
  LineElement,
  PointElement,
  Filler,
  CategoryScale,
  LinearScale,
  Tooltip,
  Legend,
);

export interface ValueLabelSpec {
  mode: "stacked-end" | "bar-end" | "diverging-bar" | "column-top" | "line-point" | "slope";
  format: (value: number, datasetIndex: number, dataIndex: number, allVisible?: boolean) => string;
  primaryRowIndex?: number;
  slopeLeftFormat?: (value: number, datasetIndex: number) => string;
  slopeRightFormat?: (value: number, datasetIndex: number) => string;
}

const props = withDefaults(
  defineProps<{
    config: ChartConfiguration<"bar" | "line">;
    ariaLabel: string;
    ariaDescribedby?: string;
    fallbackText?: string;
    height?: number;
    minWidth?: number;
    valueLabels?: ValueLabelSpec;
  }>(),
  {
    ariaDescribedby: undefined,
    fallbackText: "",
    height: 320,
    minWidth: 0,
    valueLabels: undefined,
  },
);

const MONO_FONT = '"JetBrains Mono Variable", "JetBrains Mono", ui-monospace, monospace';

const resolveBoundedCollisions = (
  items: Array<{ y: number }>,
  minY: number,
  maxY: number,
  minGap = 16,
) => {
  if (items.length === 0) return;
  items.sort((a, b) => a.y - b.y);

  // Forward pass: keep within top bound and enforce minimum vertical gap
  items[0].y = Math.max(minY, items[0].y);
  for (let i = 1; i < items.length; i++) {
    if (items[i].y - items[i - 1].y < minGap) {
      items[i].y = items[i - 1].y + minGap;
    }
  }

  // Backward pass: clamp to bottom bound and push upward if bottom overflowed
  const last = items.length - 1;
  if (items[last].y > maxY) {
    items[last].y = maxY;
    for (let i = last - 1; i >= 0; i--) {
      if (items[i + 1].y - items[i].y < minGap) {
        items[i].y = Math.max(minY, items[i + 1].y - minGap);
      }
    }
  }
};

const buildValueLabelPlugin = (spec?: ValueLabelSpec): Plugin<"bar" | "line"> => ({
  id: "rghValueLabels",
  afterDatasetsDraw(chart) {
    if (!spec) return;
    const { ctx, chartArea } = chart;
    ctx.save();
    ctx.font = `600 11.5px ${MONO_FONT}`;
    ctx.textBaseline = "middle";

    if (spec.mode === "stacked-end") {
      const count = chart.data.labels?.length ?? 0;
      const allVisible = chart.data.datasets.every((_, dsIdx) => chart.isDatasetVisible(dsIdx));
      for (let i = 0; i < count; i++) {
        let total = 0;
        let maxX = 0;
        let y = 0;
        chart.data.datasets.forEach((ds, dsIdx) => {
          if (!chart.isDatasetVisible(dsIdx)) return;
          const v = Number(ds.data[i] ?? 0);
          total += v;
          const el = chart.getDatasetMeta(dsIdx).data[i];
          if (el) {
            maxX = Math.max(maxX, el.x);
            y = el.y;
          }
        });
        if (!maxX) continue;
        const text = spec.format(total, 0, i, allVisible);
        ctx.fillStyle = i === spec.primaryRowIndex ? "#34d399" : "#e4e4e7";
        ctx.textAlign = "left";
        ctx.fillText(text, maxX + 8, y);
      }
    } else if (spec.mode === "diverging-bar") {
      const xScale = chart.scales.x;
      if (xScale) {
        const zeroX = xScale.getPixelForValue(0);
        ctx.save();
        ctx.strokeStyle = "rgba(255, 255, 255, 0.36)";
        ctx.lineWidth = 1.25;
        ctx.setLineDash([4, 4]);
        ctx.beginPath();
        ctx.moveTo(zeroX, chartArea.top);
        ctx.lineTo(zeroX, chartArea.bottom);
        ctx.stroke();
        ctx.restore();
      }
      chart.data.datasets.forEach((ds, dsIdx) => {
        if (!chart.isDatasetVisible(dsIdx)) return;
        const meta = chart.getDatasetMeta(dsIdx);
        meta.data.forEach((el, i) => {
          const raw = ds.data[i];
          if (raw === null || raw === undefined) return;
          const val = Number(raw);
          const isPrimary =
            dsIdx === 0 && (spec.primaryRowIndex === undefined || i === spec.primaryRowIndex);
          if (isPrimary) ctx.fillStyle = "#34d399";
          else if (val < 0) ctx.fillStyle = "#94a3b8";
          else if (val === 0) ctx.fillStyle = "#e4e4e7";
          else ctx.fillStyle = "#fda4af";
          const text = spec.format(val, dsIdx, i, true);
          if (val < 0) {
            ctx.textAlign = "right";
            ctx.fillText(text, el.x - 8, el.y);
          } else {
            ctx.textAlign = "left";
            ctx.fillText(text, el.x + 8, el.y);
          }
        });
      });
    } else if (spec.mode === "bar-end") {
      chart.data.datasets.forEach((ds, dsIdx) => {
        if (!chart.isDatasetVisible(dsIdx)) return;
        const meta = chart.getDatasetMeta(dsIdx);
        meta.data.forEach((el, i) => {
          const raw = ds.data[i];
          if (raw === null || raw === undefined) return;
          const val = Number(raw);
          const isPrimary =
            dsIdx === 0 && (spec.primaryRowIndex === undefined || i === spec.primaryRowIndex);
          ctx.fillStyle = isPrimary ? "#34d399" : "#e4e4e7";
          ctx.textAlign = "left";
          ctx.fillText(spec.format(val, dsIdx, i, true), el.x + 8, el.y);
        });
      });
    } else if (spec.mode === "column-top") {
      chart.data.datasets.forEach((ds, dsIdx) => {
        if (!chart.isDatasetVisible(dsIdx)) return;
        const meta = chart.getDatasetMeta(dsIdx);
        meta.data.forEach((el, i) => {
          const raw = ds.data[i];
          if (raw === null || raw === undefined) return;
          const val = Number(raw);
          ctx.fillStyle = dsIdx === 1 ? "#34d399" : "#fcd34d";
          ctx.textAlign = "center";
          ctx.textBaseline = "bottom";
          ctx.fillText(spec.format(val, dsIdx, i, true), el.x, el.y - 6);
        });
      });
    } else if (spec.mode === "line-point") {
      chart.data.datasets.forEach((ds, dsIdx) => {
        if (!chart.isDatasetVisible(dsIdx)) return;
        const meta = chart.getDatasetMeta(dsIdx);
        meta.data.forEach((el, i) => {
          const raw = ds.data[i];
          if (raw === null || raw === undefined) return;
          const val = Number(raw);
          const isEmerald = dsIdx === 1;
          // At Turn 1 both series start at the exact same value; draw only once above
          if (isEmerald && i === 0 && chart.data.datasets[0]?.data[0] === raw) return;
          ctx.fillStyle = isEmerald ? "#34d399" : "#fcd34d";
          const nearBottom = isEmerald && el.y + 20 > chartArea.bottom;
          if (nearBottom) {
            ctx.textAlign = "left";
            ctx.textBaseline = "middle";
            ctx.fillText(spec.format(val, dsIdx, i, true), el.x + 10, el.y - 2);
          } else {
            ctx.textAlign = "center";
            ctx.textBaseline = isEmerald ? "top" : "bottom";
            const dy = isEmerald ? 9 : -9;
            ctx.fillText(spec.format(val, dsIdx, i, true), el.x, el.y + dy);
          }
        });
      });
    } else if (spec.mode === "slope") {
      const leftItems: Array<{ y: number; x: number; text: string; color: string }> = [];
      const rightItems: Array<{ y: number; x: number; text: string; color: string }> = [];

      chart.data.datasets.forEach((ds, dsIdx) => {
        if (!chart.isDatasetVisible(dsIdx)) return;
        const meta = chart.getDatasetMeta(dsIdx);
        const color = typeof ds.borderColor === "string" ? ds.borderColor : "#e4e4e7";
        const p0 = meta.data[0];
        const p1 = meta.data[1];
        if (p0 && ds.data[0] != null) {
          leftItems.push({
            x: p0.x,
            y: p0.y,
            text: spec.slopeLeftFormat
              ? spec.slopeLeftFormat(Number(ds.data[0]), dsIdx)
              : spec.format(Number(ds.data[0]), dsIdx, 0, true),
            color,
          });
        }
        if (p1 && ds.data[1] != null) {
          rightItems.push({
            x: p1.x,
            y: p1.y,
            text: spec.slopeRightFormat
              ? spec.slopeRightFormat(Number(ds.data[1]), dsIdx)
              : spec.format(Number(ds.data[1]), dsIdx, 1, true),
            color,
          });
        }
      });

      const minY = chartArea.top + 8;
      const maxY = chartArea.bottom - 8;
      resolveBoundedCollisions(leftItems, minY, maxY, 16);
      resolveBoundedCollisions(rightItems, minY, maxY, 16);

      ctx.textAlign = "right";
      for (const item of leftItems) {
        ctx.fillStyle = item.color;
        ctx.fillText(item.text, item.x - 10, item.y);
      }
      ctx.textAlign = "left";
      for (const item of rightItems) {
        ctx.fillStyle = item.color;
        ctx.fillText(item.text, item.x + 10, item.y);
      }
    }

    ctx.restore();
  },
});

const canvasRef = ref<HTMLCanvasElement | null>(null);
let instance: Chart<"bar" | "line"> | null = null;

const destroyChart = () => {
  if (instance) {
    instance.destroy();
    instance = null;
  }
};

const renderChart = () => {
  if (typeof window === "undefined" || !canvasRef.value) return;
  destroyChart();
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const mergedOptions = {
    ...props.config.options,
    responsive: true,
    maintainAspectRatio: false,
    animation: reducedMotion ? false : (props.config.options?.animation ?? { duration: 420 }),
  };
  instance = new Chart(canvasRef.value, {
    ...props.config,
    options: mergedOptions,
    plugins: [...(props.config.plugins ?? []), buildValueLabelPlugin(props.valueLabels)],
  });
};

onMounted(() => {
  renderChart();
});

watch(
  () => [props.config, props.valueLabels],
  () => {
    renderChart();
  },
  { deep: false },
);

onUnmounted(() => {
  destroyChart();
});
</script>

<template>
  <div class="rgh-bm-canvas-scroll">
    <div
      class="rgh-bm-canvas-box"
      :style="{
        height: `${props.height}px`,
        minWidth: props.minWidth > 0 ? `${props.minWidth}px` : undefined,
      }">
      <canvas
        ref="canvasRef"
        role="img"
        :aria-label="props.ariaLabel"
        :aria-describedby="props.ariaDescribedby">
        {{ props.fallbackText || props.ariaLabel }}
      </canvas>
    </div>
  </div>
</template>
