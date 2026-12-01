export type InspectorAgent = { id: string; name: string };
export type InspectorExperience = {
  sequence: number;
  turnNumber: number;
  kind: string;
  text: string;
};
export type InspectorSource = {
  id: string;
  ordinal: number;
  kind: string;
  turnNumber: number;
  text: string;
  byteLength: number;
  truncated: boolean;
  producerStepId: string | null;
};
export type InspectorJob = {
  maxSteps: number;
  maxDepth: number;
  maxMeasurements: number;
  id: string;
  generation: number;
  status: string;
  startedSteps: number;
  failure: string | null;
};
export type InspectorStep = {
  id: string;
  jobGeneration: number;
  attemptGeneration: number;
  depth: number;
  status: string;
};
export type InspectorDetail = {
  budgetDiagnostics?: unknown;
  agentId: string;
  name: string;
  soul: string;
  energy: {
    staminaLevel: number;
    capacity: string;
    raw: string;
    held: string;
    available: string;
    fatigue: string;
    activityKind: string | null;
  } | null;
  assessmentState: string;
  recordedActivity: string;
  summary: string;
  headRevision: number;
  compactedThrough: number;
  retainedTurns: number;
  experiences: InspectorExperience[];
  jobs: InspectorJob[];
  selectedJobId: string | null;
  sources: InspectorSource[];
  steps: InspectorStep[];
  nextExperienceSequence: number | null;
  nextSourceOrdinal: number | null;
  stepsTruncated: boolean;
};
export type InspectorStepDetail = {
  id: string;
  ranges: { sourceId: string; start: number; end: number }[];
  input: string;
  output: string | null;
  attempts: {
    executionId: string;
    generation: number;
    jobGeneration: number;
    state: string;
    failure: string | null;
  }[];
  accounts: {
    executionId: string;
    account: string;
    reserved: string;
    accounted: string | null;
    held: string | null;
    state: string;
  }[];
  accountsTruncated: boolean;
};
export interface InspectorService {
  agents(): Promise<InspectorAgent[]>;
  detail(
    agentId: string,
    jobId: string | null,
    sourceAfter: number | null,
    experienceAfter: number,
  ): Promise<InspectorDetail>;
  step(stepId: string): Promise<InspectorStepDetail>;
}
