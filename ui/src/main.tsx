import { createRoot } from "react-dom/client";
import { ResourceApp } from "./ResourceApp.js";
import { TauriResourceAdapter } from "./platform/resourceTauri.js";
import "./style.css";
createRoot(document.getElementById("root")!).render(
  <ResourceApp service={new TauriResourceAdapter()} />,
);
