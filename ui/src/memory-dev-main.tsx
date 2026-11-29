import { createRoot } from "react-dom/client";
import { MemoryInspector } from "./MemoryInspector.js";
import { InspectorPlatformAdapter } from "./platform/inspector.js";
import "./style.css";
const service = new InspectorPlatformAdapter();
createRoot(document.getElementById("root")!).render(
  <MemoryInspector service={service} />,
);
