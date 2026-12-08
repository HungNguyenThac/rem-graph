export type DemoTheme = "light" | "dark";

export interface DemoHudState {
  shotIndex: number;
  agents: number;
  workflows: number;
  indexMode: "LOCAL" | "SHARED";
  branchMode: "BASE" | "LAYER-LENS";
  zoomText: string;
}

export type Canvas2DContext = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
export type CanvasLike = HTMLCanvasElement | OffscreenCanvas;

export interface ClusterConfig {
  id: number;
  daemonName: string;
  serviceName: string;
  daemon: { u: number; v: number };
  lensPos: { u: number; v: number };
  building: { u: number; v: number };
}

export interface MiniBay {
  id: string;
  u: number;
  v: number;
  count: number;
  max: number;
  flash: number;
  zone: "A" | "C";
  phaseIdx: number;
}

export interface BuildingState {
  clusterId: number;
  u: number;
  v: number;
  name: string;
  completedFloors: number;
  currentBlocks: number;
  maxFloors: number;
  flash: number;
}

export interface RobotState {
  zone: "A" | "C" | "D";
  role: "hero" | "phase" | "cloud";
  bayId: string;
  phaseIdx: number;
  clusterId: number;
  localIdx: number;
  homeU: number;
  homeV: number;
  hubU: number;
  hubV: number;
  u: number;
  v: number;
  phase: number;
  speed: number;
  carrying: boolean;
  deposited: boolean;
  pickupFlash: number;
  activation: number;
  waveThreshold: number;
  seed: number;
}

export interface PacketState {
  zone: "A" | "B" | "C" | "D";
  kind:
    | "selfLearn"
    | "bridge"
    | "flowWarn"
    | "planLink"
    | "compactPacket"
    | "mainTrunk"
    | "execFlow"
    | "specCard"
    | "specDispatch";
  pts: readonly (readonly [number, number, number])[];
  segLens: number[];
  totalLen: number;
  t: number;
  speed: number;
  size: number;
  color: "emerald" | "emeraldSoft" | "amber" | "blue" | "blueSoft" | "specTile";
}

// Tagged union render item — avoids allocating per-frame closures in renderQueue
export const RenderKind = {
  MiniBay: 0,
  TermsGate: 1,
  SemanticCyl: 2,
  FlowsHub: 3,
  CheckoutBox: 4,
  BillingBox: 5,
  PlanVault: 6,
  SharedDaemon: 7,
  MemPool: 8,
  Compactor: 9,
  MainDaemon: 10,
  ExecHub: 11,
  SpecBoard: 12,
  ClusterDaemon: 13,
  ClusterLens: 14,
  Building: 15,
  Robot: 16,
} as const;

export type RenderKindValue = (typeof RenderKind)[keyof typeof RenderKind];

export interface RenderItem {
  depth: number;
  kind: RenderKindValue;
  index: number;
  alpha: number;
}

export interface ThemePalette {
  paper: string;
  gridMinorRgb: string;
  gridMajor: string;
  shadow: string;
  padNeutralFill: string;
  padNeutralStroke: string;
  padEmeraldFill: string;
  padEmeraldStroke: string;
  padBlueFill: string;
  padBlueStroke: string;
  conveyorTop: string;
  conveyorLeft: string;
  conveyorRight: string;
  conveyorStroke: string;
  pillLightBg: string;
  pillLightColor: string;
  pillLightBorder: string;
  pillMutedColor: string;
  pillEmeraldBg: string;
  pillEmeraldColor: string;
  pillEmeraldBorder: string;
  pillAmberBg: string;
  pillAmberColor: string;
  pillAmberBorder: string;
  pillBlueBg: string;
  pillBlueColor: string;
  pillBlueBorder: string;
  pillDarkBg: string;
  pillDarkColor: string;
  pillDarkAccent: string;
  buildingPadFill: string;
  buildingPadStroke: string;
  storyTop: string;
  storyLeft: string;
  storyRight: string;
  storyStroke: string;
  scaffStroke: string;
  craneStroke: string;
  cylTop: string;
  cylLeft: string;
  cylRight: string;
  cylStroke: string;
  clusterTop: string;
  clusterLeft: string;
  clusterRight: string;
  clusterStroke: string;
}

export interface SpotOpacity {
  A: number;
  B: number;
  C: number;
  D: number;
}

export interface CameraViewState {
  palette: ThemePalette;
  camX: number;
  camY: number;
  camZoom: number;
}

export interface DemoDrawState extends CameraViewState {
  readonly spotOpacity: SpotOpacity;
  liveMemFill: number;
  readonly specCols: number[];
  readonly miniBays: MiniBay[];
  readonly buildings: BuildingState[];
  readonly robots: RobotState[];
  readonly packets: PacketState[];
  readonly renderPool: RenderItem[];
  renderCount: number;
  enqueue(depth: number, kind: RenderKindValue, index: number, alpha: number): void;
}
