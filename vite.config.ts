import { defineConfig } from "vite";
export default defineConfig({
  server: {
    port: 1426,
    strictPort: true,
    watch: {
      ignored: ["**/.worktrees/**", "**/.workflow-state/**", "**/target/**"],
    },
  },
  optimizeDeps: { entries: ["index.html"] },
  clearScreen: false,
});
