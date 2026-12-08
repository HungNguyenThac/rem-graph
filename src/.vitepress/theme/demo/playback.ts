export interface DemoPlaybackInputs {
  userPaused: boolean;
  intersecting: boolean;
  contentSkipped: boolean;
  tabVisible: boolean;
  backendActive?: boolean;
  disposed?: boolean;
}

/**
 * Pure playback gate: returns true only when every visibility and user-intent
 * condition allows active animation. Any false condition stops rAF completely (0% CPU).
 */
export function shouldRunDemo(inputs: DemoPlaybackInputs): boolean {
  if (inputs.disposed || inputs.backendActive === false) return false;
  return !inputs.userPaused && inputs.intersecting && !inputs.contentSkipped && inputs.tabVisible;
}

export function clampShotIndex(index: number, count: number): number {
  if (count <= 0) return 0;
  return ((Math.trunc(index) % count) + count) % count;
}

export function clampCanvasDimensions(
  width: number,
  height: number,
  dpr: number,
): { width: number; height: number; dpr: number; backingWidth: number; backingHeight: number } {
  const safeW = Math.max(160, Math.round(Number.isFinite(width) ? width : 920));
  const safeH = Math.max(90, Math.round(Number.isFinite(height) ? height : 518));
  const safeDpr = Math.min(2, Math.max(1, Number.isFinite(dpr) && dpr > 0 ? dpr : 1));
  return {
    width: safeW,
    height: safeH,
    dpr: safeDpr,
    backingWidth: Math.round(safeW * safeDpr),
    backingHeight: Math.round(safeH * safeDpr),
  };
}
