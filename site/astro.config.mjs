// The landing page. It is built to plain HTML and CSS: the app's own parts (../src) are drawn
// while the page is built, and no JavaScript is sent to the browser.
import { defineConfig } from "astro/config";
import react from "@astrojs/react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  site: "https://kajisho5.github.io",
  base: "/Livecanary",
  trailingSlash: "always",
  integrations: [react()],
  vite: {
    plugins: [tailwindcss()],
    // The app's parts live outside this folder. Take React and the rest from this folder's
    // packages, so that there is one React.
    resolve: { dedupe: ["react", "react-dom", "@tauri-apps/api"] },
    server: { fs: { allow: [".."] } },
  },
});
