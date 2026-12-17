import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte()],
  server: {
    host: "127.0.0.1",
    port: 5179,
    strictPort: true,
    allowedHosts: true,
    proxy: {
      "/api": "http://127.0.0.1:8080",
      "/mcp": "http://127.0.0.1:8080",
      "/healthz": "http://127.0.0.1:8080",
      "/install.sh": "http://127.0.0.1:8080",
      "/install.ps1": "http://127.0.0.1:8080"
    }
  }
});
