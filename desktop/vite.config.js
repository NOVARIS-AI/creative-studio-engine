import { defineConfig } from "vite";
import { fileURLToPath } from "node:url";
import { resolve } from "node:path";

const here = fileURLToPath(new URL(".", import.meta.url));

export default defineConfig({
  root: resolve(here, "../web"),
  server: { host: "127.0.0.1", port: 1420, strictPort: true },
  clearScreen: false
});
