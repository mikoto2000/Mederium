import { defineConfig } from "vite";
export default defineConfig(({ mode }) => ({
  server: {
    port: 1426,
    strictPort: true,
    watch: {
      ignored: ["**/.worktrees/**", "**/.workflow-state/**", "**/target/**"],
    },
  },
  optimizeDeps: {
    entries: [mode === "memory-dev" ? "index-memory-dev.html" : "index.html"],
  },
  build: {
    outDir: mode === "memory-dev" ? "dist-memory-dev" : "dist",
    rolldownOptions: {
      input: mode === "memory-dev" ? "index-memory-dev.html" : "index.html",
    },
  },
  clearScreen: false,
}));
