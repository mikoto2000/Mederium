import { invoke } from "@tauri-apps/api/core";
import type {
  InspectorService,
  InspectorAgent,
  InspectorDetail,
  InspectorStepDetail,
} from "../inspector.js";
export class InspectorPlatformAdapter implements InspectorService {
  agents() {
    return invoke<InspectorAgent[]>("dev_memory_agents");
  }
  detail(
    agentId: string,
    jobId: string | null,
    sourceAfter: number | null,
    experienceAfter: number,
  ) {
    return invoke<InspectorDetail>("dev_memory_detail", {
      agentId,
      jobId,
      sourceAfter,
      experienceAfter,
    });
  }
  step(stepId: string) {
    return invoke<InspectorStepDetail>("dev_memory_step", { stepId });
  }
}
