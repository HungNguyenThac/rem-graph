import { onUnmounted, ref } from "vue";
import type { HomeLocale } from "./data";

export const COPY_LABELS: Record<HomeLocale, { copy: string; copied: string; announced: string }> =
  {
    en: { copy: "Copy", copied: "Copied", announced: "Command copied to clipboard" },
    zh: { copy: "复制", copied: "已复制", announced: "命令已复制到剪贴板" },
    vi: { copy: "Sao chép", copied: "Đã chép", announced: "Đã sao chép lệnh vào bộ nhớ tạm" },
  };

export function useCopyToClipboard(getAnnouncement: () => string, resetMs = 2000) {
  const copiedId = ref<string | null>(null);
  const liveAnnouncement = ref("");
  let copyTimer: ReturnType<typeof setTimeout> | null = null;

  const handleCopy = async (id: string, text: string): Promise<boolean> => {
    let ok = false;
    try {
      if (typeof navigator !== "undefined" && navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(text);
        ok = true;
      }
    } catch {
      ok = false;
    }
    if (!ok && typeof document !== "undefined") {
      try {
        const ta = document.createElement("textarea");
        ta.value = text;
        ta.setAttribute("readonly", "");
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        ok = document.execCommand("copy");
        document.body.removeChild(ta);
      } catch {
        ok = false;
      }
    }
    if (!ok) return false;

    copiedId.value = id;
    liveAnnouncement.value = getAnnouncement();
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      if (copiedId.value === id) copiedId.value = null;
      liveAnnouncement.value = "";
      copyTimer = null;
    }, resetMs);
    return true;
  };

  onUnmounted(() => {
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = null;
  });

  return { copiedId, liveAnnouncement, handleCopy };
}
