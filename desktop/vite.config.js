import { defineConfig } from "vite";
import { resolve } from "node:path";

export default defineConfig({
  root: resolve(import.meta.dirname, "../web"),
  server: { host: "127.0.0.1", port: 1420, strictPort: true },
  clearScreen: false
});
