export type World = {
  id: string;
  name: string;
  markdown: string;
  revision: number;
  intervalSeconds: number;
  memoryTurns: number;
  compressionPercent: number;
};
export type Place = {
  id: string;
  worldId: string;
  name: string;
  markdown: string;
  revision: number;
};
export type Agent = {
  id: string;
  worldId: string;
  name: string;
  markdown: string;
  revision: number;
  modelProfileId: string | null;
};
export type Connection = {
  id: string;
  name: string;
  url: string;
  authMode: string;
  revision: number;
};
export type Profile = {
  id: string;
  connectionId: string;
  modelId: string;
  contextLimit: number;
  maxOutput: number;
  billingClass: string;
  verification: string;
  source: string;
  confirmedAt: string;
  revision: number;
};
export type Catalog = {
  world: World | null;
  place: Place | null;
  agents: Agent[];
  connections: Connection[];
  profiles: Profile[];
};
export type ControlAction = "start" | "resume" | "pause" | "stop" | "step";
export type SimulationSnapshot = {
  lifecycle: string;
  runIntent: boolean;
  turnNumber: number;
  waitingMillis: number | null;
  continuousEnabled: boolean;
  allowedControls: ControlAction[];
  agents: {
    id: string;
    name: string;
    energy: number;
    remainingRequests: number;
    grantedRequests?: number;
    consumedRequests?: number;
    heldRequests?: number;
    unknownRequests?: number;
    activity: string;
  }[];
  timeline: {
    sequence: number;
    turnNumber: number;
    kind: string;
    text: string;
    speaker: string | null;
  }[];
};
export type Snapshot = {
  catalog: Catalog;
  editingCatalog?: Catalog;
  simulation?: SimulationSnapshot;
  memberships?: Membership[];
  editingMemberships?: Membership[];
  pending?: {
    id: string;
    target: string;
    status: string;
    safeCode: string | null;
  }[];
  lifecycle: string;
  runIntent: boolean;
  realInferenceEnabled: boolean;
  credentialStorageEnabled: boolean;
  automaticRunEnabled: boolean;
};
export type Membership = {
  agentId: string;
  present: boolean;
  revision: number;
};

/** Screens depend on this contract; native IPC is injected at composition. */
export interface ApplicationService {
  snapshot(): Promise<Snapshot>;
  loadSamples(): Promise<void>;
  saveWorld(value: World): Promise<void>;
  savePlace(value: Place): Promise<void>;
  saveAgent(value: Agent): Promise<void>;
  saveConnection(value: Connection): Promise<void>;
  saveProfile(value: Profile): Promise<void>;
  control(action: ControlAction): Promise<void>;
  setMember(agentId: string, present: boolean): Promise<void>;
  introduceTheme(text: string): Promise<void>;
  grantMockRequests(agentId: string, amount: number): Promise<void>;
  setCredential(connectionId: string, secret: string): Promise<void>;
  deleteCredential(connectionId: string): Promise<void>;
}
