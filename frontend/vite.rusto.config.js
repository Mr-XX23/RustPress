import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const root = path.dirname(fileURLToPath(import.meta.url));

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      "@": path.resolve(root, "./src"),
    },
  },
  build: {
    outDir: "../plugins/visual-editor/assets",
    emptyOutDir: false,
    cssCodeSplit: false,
    rollupOptions: {
      input: "src/rusto/main.jsx",
      output: {
        entryFileNames: "editor.js",
        assetFileNames: "editor[extname]",
      },
    },
  },
});
