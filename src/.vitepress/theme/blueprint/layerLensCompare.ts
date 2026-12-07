export type BranchId = "a" | "b";
export type BranchDisplayMode = "both" | BranchId;
export type CompareLocale = "zh" | "en" | "vi";

export interface LayerLensTargetSpec {
  symbol: string;
  file: string;
  line: number;
  affectedSymbols: number;
  corpus: string;
}

export interface LayerLensBranchSpec {
  id: BranchId;
  badge: "A" | "B";
  ref: string;
  callerFile: string;
  callerSymbol: string;
  callerLine: number;
  directCall: string;
  command: string;
}

export interface LayerLensLocaleCopy {
  tablistLabel: string;
  sharedBadge: string;
  sharedTargetLabel: string;
  affectedSummary: string;
  callerFileLabel: string;
  directCallerLabel: string;
  relationLabel: string;
  flowEdgeLabel: string;
  commandLabel: string;
  branches: Record<
    BranchId,
    {
      tabLabel: string;
      markerLabel: string;
      flowNote: string;
    }
  >;
}

export const BRANCH_IDS: readonly BranchId[] = ["a", "b"] as const;

/**
 * Verified Click 8.1.7 (874ca2bc) target facts from T2 evidence transcript.
 */
export const LAYER_LENS_TARGET: Readonly<LayerLensTargetSpec> = {
  symbol: "strip_ansi",
  file: "src/click/_compat.py",
  line: 485,
  affectedSymbols: 10,
  corpus: "Click 8.1.7 · 874ca2bc",
};

/**
 * Verified Click 8.1.7 worktree A (main) vs worktree B (fixture/plain-output)
 * direct callers in src/click/termui.py from T2 evidence transcript.
 */
export const LAYER_LENS_BRANCHES: Readonly<Record<BranchId, Readonly<LayerLensBranchSpec>>> = {
  a: {
    id: "a",
    badge: "A",
    ref: "main",
    callerFile: "src/click/termui.py",
    callerSymbol: "unstyle",
    callerLine: 591,
    directCall: "unstyle:591 → strip_ansi:485",
    command: "rem-graph impact strip_ansi --depth 1 --file src/click/_compat.py -p A",
  },
  b: {
    id: "b",
    badge: "B",
    ref: "fixture/plain-output",
    callerFile: "src/click/termui.py",
    callerSymbol: "plain_terminal_text",
    callerLine: 603,
    directCall: "plain_terminal_text:603 → strip_ansi:485",
    command: "rem-graph impact strip_ansi --depth 1 --file src/click/_compat.py -p B",
  },
};

export const LAYER_LENS_COPY: Readonly<Record<CompareLocale, Readonly<LayerLensLocaleCopy>>> = {
  en: {
    tablistLabel: "Compare Click 8.1.7 worktrees for strip_ansi",
    sharedBadge: "Unchanged in A & B",
    sharedTargetLabel: "Fixed target symbol",
    affectedSummary: "10 affected symbols (depth 1)",
    callerFileLabel: "Caller file",
    directCallerLabel: "Direct caller",
    relationLabel: "Direct relation",
    flowEdgeLabel: "Flow plain-output",
    commandLabel: "CLI command",
    branches: {
      a: {
        tabLabel: "Worktree A · main",
        markerLabel: "Base worktree A",
        flowNote: "Observed calls (index): 1 -> 2 (unstyle calls strip_ansi directly)",
      },
      b: {
        tabLabel: "Worktree B · fixture/plain-output",
        markerLabel: "Overlay worktree B",
        flowNote: "No direct 1 -> 2 edge from unstyle (delegated to plain_terminal_text)",
      },
    },
  },
  zh: {
    tablistLabel: "对比 strip_ansi 所在的 Click 8.1.7 工作树",
    sharedBadge: "A 与 B 保持一致",
    sharedTargetLabel: "固定目标符号",
    affectedSummary: "共 10 个受影响符号（depth 1）",
    callerFileLabel: "调用方文件",
    directCallerLabel: "直接调用方",
    relationLabel: "直接调用关系",
    flowEdgeLabel: "流程 plain-output",
    commandLabel: "CLI 命令",
    branches: {
      a: {
        tabLabel: "工作树 A · main",
        markerLabel: "基准工作树 A",
        flowNote: "索引观测到 Observed calls (index): 1 -> 2（unstyle 直接调用 strip_ansi）",
      },
      b: {
        tabLabel: "工作树 B · fixture/plain-output",
        markerLabel: "叠加工作树 B",
        flowNote: "无 unstyle → strip_ansi 的直接 1 -> 2 边（已交由 plain_terminal_text）",
      },
    },
  },
  vi: {
    tablistLabel: "So sánh hai worktree Click 8.1.7 cho strip_ansi",
    sharedBadge: "Giữ nguyên ở cả A và B",
    sharedTargetLabel: "Symbol đích cố định",
    affectedSummary: "10 symbol bị ảnh hưởng (depth 1)",
    callerFileLabel: "File gọi trực tiếp",
    directCallerLabel: "Caller trực tiếp",
    relationLabel: "Quan hệ trực tiếp",
    flowEdgeLabel: "Flow plain-output",
    commandLabel: "Lệnh CLI",
    branches: {
      a: {
        tabLabel: "Worktree A · main",
        markerLabel: "Worktree gốc A",
        flowNote:
          "Index ghi nhận Observed calls (index): 1 -> 2 (unstyle gọi trực tiếp strip_ansi)",
      },
      b: {
        tabLabel: "Worktree B · fixture/plain-output",
        markerLabel: "Worktree nhánh B",
        flowNote: "Không có cạnh trực tiếp 1 -> 2 từ unstyle (đã chuyển qua plain_terminal_text)",
      },
    },
  },
};

export function resolveCompareLocale(lang: string): CompareLocale {
  const normalized = lang.trim().toLowerCase();
  if (normalized.startsWith("zh")) return "zh";
  if (normalized.startsWith("vi")) return "vi";
  return "en";
}

export function branchVisibility(mode: BranchDisplayMode): { showA: boolean; showB: boolean } {
  return {
    showA: mode !== "b",
    showB: mode !== "a",
  };
}

export function isTabPanelHidden(
  isHydrated: boolean,
  selectedBranch: BranchId,
  panelBranch: BranchId,
): boolean {
  return isHydrated && selectedBranch !== panelBranch;
}

/**
 * Horizontal WAI-ARIA tablist keyboard navigation.
 * Leaves ArrowUp / ArrowDown unbound so vertical page scrolling is preserved.
 */
export function nextTabIndexForKey(
  key: string,
  currentIndex: number,
  count: number,
): number | null {
  if (count <= 0) return null;
  if (key === "ArrowRight") return (currentIndex + 1) % count;
  if (key === "ArrowLeft") return (currentIndex - 1 + count) % count;
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  return null;
}
