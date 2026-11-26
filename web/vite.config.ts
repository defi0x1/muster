import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const broker = "http://127.0.0.1:7777";

export default defineConfig({
  plugins: [react()],
  server: {
    proxy: {
      "/api": { target: broker, ws: true },
      "/worker": { target: broker, ws: true },
      "/git": { target: broker },
    },
  },
  build: { outDir: "dist", chunkSizeWarningLimit: 1000 },
});
