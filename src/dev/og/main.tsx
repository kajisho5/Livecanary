// The picture shown when the landing page is shared (og:image), 1200 × 630. Not part of the app:
// opened only during development at /src/dev/og/index.html?lang=en|ja, and photographed by
// shoot.mjs into site/public. It is the top of the landing page: the same title, the same screen.

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../../index.css";
import type { Lang } from "../../types";
import { Logo } from "../../ui";
import { Checklist } from "../../views/Checklist";
import { scenes } from "../preview";
import { w } from "../../../site/src/words";

const lang: Lang = new URLSearchParams(window.location.search).get("lang") === "ja" ? "ja" : "en";
document.documentElement.lang = lang;
const nothing = () => undefined;

function Card() {
  return (
    <div id="card" className="relative flex h-[630px] w-[1200px] overflow-hidden bg-panel text-ink">
      <div className="flex w-[640px] flex-col justify-between py-16 pl-16">
        <div className="flex items-center gap-3">
          <Logo size={36} />
          <span className="text-[28px] font-semibold">Livecanary</span>
        </div>
        <h1
          className={`m-0 font-semibold tracking-[-0.02em] [text-wrap:balance] [word-break:auto-phrase] ${lang === "ja" ? "text-[54px] leading-[1.3]" : "text-[56px] leading-[1.12]"}`}
        >
          {w.title[lang]}
        </h1>
        <span className="text-[22px] text-mute">kajisho5.github.io/Livecanary</span>
      </div>
      <div className="absolute top-16 right-16 w-[400px] overflow-hidden rounded-[10px] ring-1 ring-edge [zoom:1.1]" inert>
        <Checklist lang={lang} report={scenes.check} load={null} notices={[]} go={nothing} onSaveBaseline={nothing} />
      </div>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Card />
  </StrictMode>,
);
