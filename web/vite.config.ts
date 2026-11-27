import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const broker = "http://127.0.0.1:7777";

export default defineConfig({
  plugins: [react()],
  server: {
    // changeOrigin: the broker serves only Host 127.0.0.1:<port> (DNS-rebinding check).
    proxy: {
      "/api": { target: broker, ws: true, changeOrigin: true },
      "/worker": { target: broker, ws: true, changeOrigin: true },
      "/git": { target: broker, changeOrigin: true },
    },
  },
  build: { outDir: "dist", chunkSizeWarningLimit: 1000 },
});
