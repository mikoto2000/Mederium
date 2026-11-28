import { createRoot } from "react-dom/client";
import { App } from "./App.js";
import { TauriPlatformAdapter } from "./platform/tauri.js";
import "./style.css";
createRoot(document.getElementById("root")!).render(
  <App service={new TauriPlatformAdapter()} />,
);
