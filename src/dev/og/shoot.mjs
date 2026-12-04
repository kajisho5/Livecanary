// Photographs the share card in English and Japanese into site/public. Start `npm run dev` first (or set DEV_URL to where it runs),
// then run `node src/dev/og/shoot.mjs` from the repository's top folder.
import { createRequire } from "node:module";

// Playwright is not one of the project's packages: this uses the one installed on the machine.
const { chromium } = createRequire(import.meta.url)("playwright");

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, deviceScaleFactor: 1 });
for (const lang of ["en", "ja"]) {
  await page.goto(`${process.env.DEV_URL ?? "http://localhost:1420/"}src/dev/og/index.html?lang=${lang}`);
  await page.evaluate(() => document.fonts.ready);
  await page.locator("#card").screenshot({ path: `site/public/og-${lang}.png` });
}
await browser.close();
