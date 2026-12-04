// Landing page mock-ups: three directions to choose from. Not part of the app and not the page
// itself: opened only during development, at /src/dev/lp/index.html?plan=a|b|c&lang=ja. Nothing on
// these pages works. The app screens are the real checklist drawn with the made-up preview data.

import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "../../index.css";
import type { Lang, Report, RowStatus } from "../../types";
import { Glyph, Logo, Station } from "../../ui";
import { Checklist } from "../../views/Checklist";
import { scenes } from "../preview";
import logoOnDark from "../../../assets/logo/logo-on-dark.svg";
import logoOnLight from "../../../assets/logo/logo-on-light.svg";
import { say, w } from "./words";

const params = new URLSearchParams(window.location.search);
const plan = params.get("plan") ?? "a";
const lang: Lang = params.get("lang") === "ja" ? "ja" : "en";
document.documentElement.lang = lang;
// Keep the last line of a paragraph from holding a single word or a lone "ん。".
const style = document.createElement("style");
style.textContent = "p, li { text-wrap: pretty; }";
document.head.append(style);
const nothing = () => undefined;
const s = (word: Record<Lang, string>) => say(lang, word);

/** One app window, drawn with the real checklist. `zoom` shrinks it as a whole, like a picture. */
function Screen({ report, zoom = 1, light }: { report: Report; zoom?: number; light?: boolean }) {
  // Never wider than a phone's screen, less the page's side margins.
  const fit = Math.min(zoom, (window.innerWidth - 40) / 400);
  return (
    <div style={{ zoom: fit }} className={`w-[400px] shrink-0 overflow-hidden rounded-[10px] bg-panel text-left text-ink ${light ? "" : "ring-1 ring-edge"}`}>
      <Checklist lang={lang} report={report} load={null} notices={[]} go={nothing} onSaveBaseline={nothing} />
    </div>
  );
}

function Download({ light, small }: { light?: boolean; small?: boolean }) {
  const solid = light ? "bg-[#1E2127] text-[#F3F1EC] border-[#1E2127]" : "bg-ink text-panel border-ink";
  const outline = light ? "text-[#1E2127] border-[#8A8F97]" : "text-ink border-faint";
  const one = (label: string, sub: string, look: string) => (
    <a href="#" className={`inline-flex min-h-12 flex-col justify-center rounded-full border-[1.5px] px-6 py-2 no-underline ${look}`}>
      <span className="text-[15px] font-semibold whitespace-nowrap">{label}</span>
      {!small && <span className="text-xs opacity-75">{sub}</span>}
    </a>
  );
  return (
    <div className="flex flex-wrap gap-3">
      {one(s(w.windows), s(w.windowsSub), solid)}
      {one(s(w.mac), s(w.macSub), outline)}
    </div>
  );
}

function LangLink({ light }: { light?: boolean }) {
  return <a href={`?plan=${plan}&lang=${lang === "ja" ? "en" : "ja"}`} className={`text-sm underline underline-offset-2 ${light ? "text-[#1E2127]" : "text-ink"}`}>{s(w.other)}</a>;
}

function Bottom({ light }: { light?: boolean }) {
  const mute = light ? "text-[#5B6068]" : "text-mute";
  return (
    <footer className={`flex flex-col gap-3 text-[13px] leading-relaxed ${mute}`}>
      <p className="m-0 max-w-[720px]">{s(w.notObs)}</p>
      <div className="flex flex-wrap gap-x-6 gap-y-1">
        <a href="#" className="underline underline-offset-2">{s(w.source)}</a>
        <span>{s(w.license)}</span>
        <span>© 2026 SEVENTHWELL</span>
      </div>
    </footer>
  );
}

/* ---------- A: the page is a checklist. Every section is a stop on one line. ---------- */

function PlanA() {
  const stop = (status: RowStatus, title: string, body: ReactNode, first?: boolean, last?: boolean) => (
    <Station status={status} lang={lang} title={<span className="text-[22px] leading-snug">{title}</span>} first={first} last={last}>
      <div className="flex flex-col gap-3 pb-6 text-[15px] leading-relaxed text-mute">{body}</div>
    </Station>
  );
  return (
    <div className="min-h-full bg-panel">
      <header className="mx-auto flex h-16 max-w-[1120px] items-center justify-between px-5 md:px-8">
        <div className="flex items-center gap-3">
          <Logo size={24} />
          <span className="text-[17px] font-semibold">Livecanary</span>
        </div>
        <LangLink />
      </header>

      <section className="mx-auto grid max-w-[1120px] items-start gap-12 px-5 pt-10 pb-16 md:grid-cols-[1fr_400px] md:px-8 md:pt-16">
        <div className="flex flex-col gap-6">
          <h1 className="m-0 [text-wrap:balance] [word-break:auto-phrase] text-[36px] leading-[1.15] font-semibold tracking-[-0.02em] md:text-[52px]">{s(w.title)}</h1>
          <p className="m-0 max-w-[560px] text-[17px] leading-relaxed text-mute">{s(w.lead)}</p>
          <Download />
          <p className="m-0 max-w-[560px] text-sm leading-relaxed text-mute">{s(w.early)}</p>
        </div>
        <div className="flex justify-center md:justify-end">
          <Screen report={scenes.check} zoom={lang === "ja" ? 0.94 : 1} />
        </div>
      </section>

      <section className="mx-auto max-w-[760px] px-5 pb-20 md:px-8">
        {stop("clear", s(w.checksTitle), (
          <ol className="m-0 flex list-none flex-col gap-4 p-0">
            {w.checks.map((c, i) => (
              <li key={i} className="flex gap-4">
                <span className="w-5 shrink-0 text-ink tabular-nums">{i + 1}</span>
                <span>
                  <span className="font-semibold text-ink">{c[lang][0]}</span>
                  <br />
                  {c[lang][1]}
                </span>
              </li>
            ))}
          </ol>
        ), true)}
        {stop("no_data", s(w.unknownTitle), <p className="m-0">{s(w.unknown)}</p>)}
        {stop("clear", s(w.statesTitle), (
          <>
            <p className="m-0">{s(w.states)}</p>
            <div className="flex gap-3 overflow-x-auto pb-2">
              <Screen report={scenes.clear} zoom={0.55} />
              <Screen report={scenes.check} zoom={0.55} />
              <Screen report={scenes.alert} zoom={0.55} />
            </div>
          </>
        ))}
        {stop("clear", s(w.neverTitle), (
          <ul className="m-0 flex list-none flex-col gap-3 p-0">
            {w.never.map((n, i) => (
              <li key={i}>
                <span className="font-semibold text-ink">{n[lang][0]}</span>
                <br />
                {n[lang][1]}
              </li>
            ))}
          </ul>
        ))}
        {stop("clear", s(w.installTitle), (
          <>
            <p className="m-0">{s(w.install)}</p>
            <p className="m-0">{s(w.noIntel)}</p>
            <Download small />
          </>
        ), false, true)}
      </section>

      <div className="mx-auto max-w-[1120px] border-t border-edge px-5 py-8 md:px-8">
        <Bottom />
      </div>
    </div>
  );
}

/* ---------- B: the product first. Three real screens, then short columns. ---------- */

function PlanB() {
  return (
    <div className="min-h-full bg-well">
      <header className="mx-auto flex h-16 max-w-[1200px] items-center justify-between px-5 md:px-8">
        <img src={logoOnDark} alt="Livecanary" className="h-7" />
        <LangLink />
      </header>

      <section className="mx-auto flex max-w-[860px] flex-col items-center gap-6 px-5 pt-14 pb-12 text-center md:pt-20">
        <h1 className="m-0 [text-wrap:balance] [word-break:auto-phrase] text-[34px] leading-[1.15] font-semibold tracking-[-0.02em] md:text-[54px]">{s(w.title)}</h1>
        <p className="m-0 max-w-[640px] text-[17px] leading-relaxed text-mute">{s(w.lead)}</p>
        <div className="flex justify-center">
          <Download />
        </div>
        <p className="m-0 text-sm text-mute">{s(w.early)}</p>
      </section>

      <section className="overflow-hidden px-5 pb-6">
        <div className="mx-auto flex max-w-[1200px] items-start justify-center gap-6">
          <div className="hidden lg:block">
            <Screen report={scenes.clear} zoom={0.86} />
          </div>
          <Screen report={scenes.check} zoom={0.86} />
          <div className="hidden lg:block">
            <Screen report={scenes.alert} zoom={0.86} />
          </div>
        </div>
        <p className="mx-auto mt-6 max-w-[640px] text-center text-sm leading-relaxed text-mute">
          <span className="font-semibold text-ink">{s(w.statesTitle)}</span> {s(w.states)}
        </p>
      </section>

      <section className="mx-auto grid max-w-[1200px] gap-x-10 gap-y-8 px-5 pt-16 pb-16 md:grid-cols-3 md:px-8">
        <h2 className="m-0 [text-wrap:balance] [word-break:auto-phrase] text-[26px] leading-snug font-semibold md:col-span-3">{s(w.checksTitle)}</h2>
        {w.checks.map((c, i) => (
          <div key={i} className="flex flex-col gap-2 border-t border-edge pt-4">
            <div className="flex items-center gap-3">
              <span className="text-[15px] text-mute tabular-nums">{i + 1}</span>
              <span className="text-[17px] font-semibold">{c[lang][0]}</span>
            </div>
            <p className="m-0 text-[15px] leading-relaxed text-mute">{c[lang][1]}</p>
          </div>
        ))}
        <div className="flex flex-col gap-2 border-t border-edge pt-4">
          <div className="flex items-center gap-3">
            <Glyph status="no_data" lang={lang} size={20} />
            <span className="text-[17px] font-semibold">{s(w.unknownTitle)}</span>
          </div>
          <p className="m-0 text-[15px] leading-relaxed text-mute">{s(w.unknown)}</p>
        </div>
      </section>

      <section className="bg-panel">
        <div className="mx-auto grid max-w-[1200px] gap-10 px-5 py-16 md:grid-cols-[320px_1fr] md:px-8">
          <h2 className="m-0 [text-wrap:balance] [word-break:auto-phrase] text-[26px] leading-snug font-semibold">{s(w.neverTitle)}</h2>
          <ul className="m-0 flex list-none flex-col p-0">
            {w.never.map((n, i) => (
              <li key={i} className="grid gap-1 border-t border-edge py-4 md:grid-cols-[260px_1fr] md:gap-6">
                <span className="text-[17px] font-semibold">{n[lang][0]}</span>
                <span className="text-[15px] leading-relaxed text-mute">{n[lang][1]}</span>
              </li>
            ))}
          </ul>
        </div>
      </section>

      <section className="mx-auto flex max-w-[860px] flex-col items-center gap-5 px-5 py-16 text-center">
        <h2 className="m-0 [text-wrap:balance] [word-break:auto-phrase] text-[26px] font-semibold">{s(w.installTitle)}</h2>
        <p className="m-0 text-[15px] leading-relaxed text-mute">
          {s(w.install)} {s(w.noIntel)}
        </p>
        <Download />
      </section>

      <div className="mx-auto max-w-[1200px] border-t border-edge px-5 py-8 md:px-8">
        <Bottom />
      </div>
    </div>
  );
}

/* ---------- C: a light page to read. Black bird, big numbers, one dark screen. ---------- */

function PlanC() {
  const ink = "text-[#1E2127]";
  const mute = "text-[#5B6068]";
  const rule = "border-[#D6D3CC]";
  const part = (n: string, title: string, body: ReactNode) => (
    <section className={`grid gap-4 border-t ${rule} py-12 md:grid-cols-[200px_1fr] md:gap-10`}>
      <div className="text-[44px] leading-none font-medium tracking-[-0.03em] text-[#1E2127] tabular-nums md:text-[64px]">{n}</div>
      <div className="flex flex-col gap-4">
        <h2 className={`m-0 [text-wrap:balance] [word-break:auto-phrase] text-[26px] leading-snug font-semibold tracking-[-0.01em] ${ink} md:text-[30px]`}>{title}</h2>
        {body}
      </div>
    </section>
  );
  const text = `m-0 max-w-[620px] text-[16px] leading-[1.8] ${mute}`;
  return (
    <div className={`min-h-full bg-[#F3F1EC] ${ink}`} style={{ colorScheme: "light" }}>
      <header className="mx-auto flex h-20 max-w-[1080px] items-center justify-between px-5 md:px-8">
        <img src={logoOnLight} alt="Livecanary" className="h-7" />
        <LangLink light />
      </header>

      <section className="mx-auto grid max-w-[1080px] items-end gap-12 px-5 pt-12 pb-16 md:grid-cols-[1fr_360px] md:px-8 md:pt-20">
        <div className="flex flex-col gap-7">
          <h1 className="m-0 [text-wrap:balance] [word-break:auto-phrase] text-[38px] leading-[1.12] font-semibold tracking-[-0.025em] md:text-[64px]">{s(w.title)}</h1>
          <p className={`m-0 max-w-[560px] text-[18px] leading-[1.75] ${mute}`}>{s(w.lead)}</p>
          <Download light />
          <p className={`m-0 max-w-[560px] text-sm leading-relaxed ${mute}`}>{s(w.early)}</p>
        </div>
        <div className="flex justify-center md:justify-end">
          <div className="rounded-[14px] bg-[#0C0D10] p-2.5">
            <Screen report={scenes.check} zoom={0.84} light />
          </div>
        </div>
      </section>

      <main className="mx-auto max-w-[1080px] px-5 md:px-8">
        {part("01", s(w.checksTitle), (
          <ol className="m-0 flex list-none flex-col gap-5 p-0">
            {w.checks.map((c, i) => (
              <li key={i} className="max-w-[620px]">
                <span className="text-[17px] font-semibold">{c[lang][0]}</span>
                <p className={`${text} mt-1`}>{c[lang][1]}</p>
              </li>
            ))}
          </ol>
        ))}
        {part("02", s(w.unknownTitle), <p className={text}>{s(w.unknown)}</p>)}
        {part("03", s(w.neverTitle), (
          <ul className="m-0 flex list-none flex-col gap-5 p-0">
            {w.never.map((n, i) => (
              <li key={i} className="max-w-[620px]">
                <span className="text-[17px] font-semibold">{n[lang][0]}</span>
                <p className={`${text} mt-1`}>{n[lang][1]}</p>
              </li>
            ))}
          </ul>
        ))}
        {part("04", s(w.installTitle), (
          <>
            <p className={text}>
              {s(w.install)} {s(w.noIntel)}
            </p>
            <Download light />
          </>
        ))}
      </main>

      <div className={`mx-auto max-w-[1080px] border-t ${rule} px-5 py-10 md:px-8`}>
        <Bottom light />
      </div>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<StrictMode>{plan === "b" ? <PlanB /> : plan === "c" ? <PlanC /> : <PlanA />}</StrictMode>);
