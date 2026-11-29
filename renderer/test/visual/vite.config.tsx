import { mergeConfig } from "vite";
import rendererConfig from "../../vite.config.tsx";

export default mergeConfig(rendererConfig, {
  server: { hmr: false, watch: null },
  optimizeDeps: { entries: ["test/visual/index.html"] },
});
