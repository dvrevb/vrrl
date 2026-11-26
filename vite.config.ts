import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { resolve } from "node:path";
import process from "node:process";

const host = process.env.TAURI_DEV_HOST;

// Build tooling only: the per-platform target picks the webview engine's
// syntax level (WebView2 is Chromium, WKWebView and WebKitGTK are WebKit).
// Runtime code never checks the OS; it reads PlatformInfo from Rust.
const target =
  process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari15";

export default defineConfig({
  plugins: [svelte()],

  // Keep Rust errors visible in `tauri dev`.
  clearScreen: false,
  envPrefix: ["VITE_", "TAURI_ENV_"],

  server: {
    // Tauri expects a fixed port.
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },

  build: {
    target,
    minify: process.env.TAURI_ENV_DEBUG ? false : "oxc",
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
    rollupOptions: {
      input: {
        wheel: resolve(import.meta.dirname, "index.html"),
        settings: resolve(import.meta.dirname, "settings.html"),
      },
    },
  },

  test: {
    include: ["src/**/*.test.ts"],
    environment: "node",
  },
});
