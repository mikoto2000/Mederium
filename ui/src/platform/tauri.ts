import { invoke } from "@tauri-apps/api/core";
import type {
  ApplicationService,
  Snapshot,
  World,
  Place,
  Agent,
  Connection,
  Profile,
} from "../application.js";

/** Only this adapter knows Tauri. No HTTP, filesystem or secret read bridge. */
export class TauriPlatformAdapter implements ApplicationService {
  snapshot() {
    return invoke<Snapshot>("snapshot");
  }
  loadSamples() {
    return invoke<void>("load_samples");
  }
  saveWorld(value: World) {
    return invoke<void>("save_world", { value });
  }
  savePlace(value: Place) {
    return invoke<void>("save_place", { value });
  }
  saveAgent(value: Agent) {
    return invoke<void>("save_agent", { value });
  }
  saveConnection(value: Connection) {
    return invoke<void>("save_connection", { value });
  }
  saveProfile(value: Profile) {
    return invoke<void>("save_profile", { value });
  }
  setCredential(connectionId: string, secret: string) {
    return invoke<void>("set_credential", { connectionId, secret });
  }
  deleteCredential(connectionId: string) {
    return invoke<void>("delete_credential", { connectionId });
  }
}
