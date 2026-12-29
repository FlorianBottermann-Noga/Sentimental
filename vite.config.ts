import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { hinweiseErzeugen } from "./werkzeuge/hinweise/hinweise.mjs";

/**
 * Legt die Lizenzhinweise aller eingebauten Bausteine als `drittanbieter.json` ins Bundle.
 * Die npm-Pakete kommen aus genau den Modulen, die in diesem Bundle stecken.
 */
function drittanbieter(): Plugin {
  return {
    name: "drittanbieter",
    apply: "build",
    generateBundle(_, bundle) {
      const module = new Set<string>();
      for (const teil of Object.values(bundle)) if (teil.type === "chunk") for (const id of teil.moduleIds) module.add(id);
      const hinweise = hinweiseErzeugen({ module: [...module] });
      this.emitFile({ type: "asset", fileName: "drittanbieter.json", source: JSON.stringify(hinweise) });
    },
  };
}

// Tauri erwartet einen festen Port; Fehler im Terminal sollen sichtbar bleiben.
export default defineConfig({
  plugins: [svelte(), drittanbieter()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/target/**"] } },
  build: { target: "es2022", outDir: "dist", emptyOutDir: true },
});
