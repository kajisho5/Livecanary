// The whole landing page, plan A of docs/design.ja.md chapter 23: the page is a checklist, and every
// part is a stop on one line. Drawn while the page is built; nothing here runs in the browser.
// The app screens are the app's own checklist with its made-up preview data.

import type { ReactNode } from "react";
import { scenes } from "../../../src/dev/preview";
import type { Lang, Report, RowStatus } from "../../../src/types";
import { Logo, Station } from "../../../src/ui";
import { Checklist } from "../../../src/views/Checklist";
import { w } from "../words";

const RELEASES = "https://github.com/kajisho5/Livecanary/releases";
const SOURCE = "https://github.com/kajisho5/Livecanary";
const APPLE_HELP: Record<Lang, string> = {
  en: "https://support.apple.com/guide/mac-help/mh40616/mac",
  ja: "https://support.apple.com/ja-jp/guide/mac-help/mh40616/mac",
};
const nothing = () => undefined;

/** One app window. `small` draws it at a little over half size, to show three side by side. */
function Screen({ lang, report, small }: { lang: Lang; report: Report; small?: boolean }) {
  return (
    <div
      className={`w-[400px] shrink-0 overflow-hidden rounded-[10px] bg-panel text-left text-ink ring-1 ring-edge ${small ? "[zoom:0.55]" : "[zoom:0.85] sm:[zoom:1]"}`}
      // The screen is a picture of the app: its buttons do nothing here.
      inert
    >
      <Checklist lang={lang} report={report} load={null} notices={[]} go={nothing} onSaveBaseline={nothing} />
    </div>
  );
}

function Download({ lang, small }: { lang: Lang; small?: boolean }) {
  const one = (label: string, sub: string, look: string) => (
    <a href={RELEASES} className={`inline-flex min-h-12 flex-col justify-center rounded-full border-[1.5px] px-6 py-2 no-underline ${look}`}>
      <span className="text-[15px] font-semibold whitespace-nowrap">{label}</span>
      {!small && <span className="text-xs text-current opacity-75">{sub}</span>}
    </a>
  );
  return (
    <div className="flex flex-wrap gap-3">
      {one(w.windows[lang], w.windowsSub[lang], "bg-ink text-panel border-ink")}
      {one(w.mac[lang], w.macSub[lang], "text-ink border-faint")}
    </div>
  );
}

function Stop({ lang, status, title, first, last, children }: { lang: Lang; status: RowStatus; title: string; first?: boolean; last?: boolean; children: ReactNode }) {
  return (
    <Station status={status} lang={lang} title={<h2 className="m-0 text-[22px] leading-snug font-semibold">{title}</h2>} first={first} last={last}>
      <div className="flex flex-col gap-3 pb-6 text-[15px] leading-relaxed text-mute">{children}</div>
    </Station>
  );
}

function Pairs({ items, lang, numbered }: { items: Record<Lang, [string, string]>[]; lang: Lang; numbered?: boolean }) {
  const List = numbered ? "ol" : "ul";
  return (
    <List className="m-0 flex list-none flex-col gap-4 p-0">
      {items.map((item, i) => (
        <li key={item.en[0]} className="flex gap-4">
          {numbered && <span className="w-5 shrink-0 text-ink tabular-nums">{i + 1}</span>}
          <span>
            <span className="font-semibold text-ink">{item[lang][0]}</span>
            <br />
            {item[lang][1]}
          </span>
        </li>
      ))}
    </List>
  );
}

export function Landing({ lang, otherHref }: { lang: Lang; otherHref: string }) {
  return (
    <div className="min-h-full bg-panel">
      <header className="mx-auto flex h-16 max-w-[1120px] items-center justify-between px-5 md:px-8">
        <div className="flex items-center gap-3">
          <Logo size={24} />
          <span className="text-[17px] font-semibold">Livecanary</span>
        </div>
        <a href={otherHref} lang={lang === "ja" ? "en" : "ja"} className="text-sm text-ink underline underline-offset-2">
          {w.other[lang]}
        </a>
      </header>

      <main>
        <section className="mx-auto grid max-w-[1120px] items-start gap-12 px-5 pt-10 pb-16 md:grid-cols-[1fr_400px] md:px-8 md:pt-16">
          <div className="flex flex-col gap-6">
            <h1 className="m-0 text-[36px] leading-[1.15] font-semibold tracking-[-0.02em] md:text-[52px]">{w.title[lang]}</h1>
            <p className="m-0 max-w-[560px] text-[17px] leading-relaxed text-mute">{w.lead[lang]}</p>
            <Download lang={lang} />
            <p className="m-0 max-w-[560px] text-sm leading-relaxed text-mute">{w.early[lang]}</p>
          </div>
          <div className="flex justify-center md:justify-end">
            <Screen lang={lang} report={scenes.check} />
          </div>
        </section>

        <div className="mx-auto max-w-[760px] px-5 pb-20 md:px-8">
          <Stop lang={lang} status="clear" title={w.whenTitle[lang]} first>
            <Pairs items={w.when} lang={lang} />
          </Stop>
          <Stop lang={lang} status="clear" title={w.checksTitle[lang]}>
            <Pairs items={w.checks} lang={lang} numbered />
          </Stop>
          <Stop lang={lang} status="no_data" title={w.unknownTitle[lang]}>
            <p className="m-0">{w.unknown[lang]}</p>
          </Stop>
          <Stop lang={lang} status="clear" title={w.statesTitle[lang]}>
            <p className="m-0">{w.states[lang]}</p>
            <div className="flex gap-3 overflow-x-auto pb-2" role="region" tabIndex={0} aria-label={w.statesTitle[lang]}>
              <Screen lang={lang} report={scenes.clear} small />
              <Screen lang={lang} report={scenes.check} small />
              <Screen lang={lang} report={scenes.alert} small />
            </div>
          </Stop>
          <Stop lang={lang} status="clear" title={w.neverTitle[lang]}>
            <Pairs items={w.never} lang={lang} />
          </Stop>
          <Stop lang={lang} status="clear" title={w.useTitle[lang]}>
            <Pairs items={w.use} lang={lang} numbered />
          </Stop>
          <Stop lang={lang} status="clear" title={w.installTitle[lang]} last>
            <p className="m-0">{w.install[lang]}</p>
            <p className="m-0">
              <a href={APPLE_HELP[lang]} className="text-ink underline underline-offset-2">
                {w.appleHelp[lang]}
              </a>
            </p>
            <p className="m-0">{w.noLinux[lang]}</p>
            <Download lang={lang} small />
          </Stop>
        </div>
      </main>

      <footer className="mx-auto flex max-w-[1120px] flex-col gap-3 border-t border-edge px-5 py-8 text-[13px] leading-relaxed text-mute md:px-8">
        <p className="m-0 max-w-[720px]">{w.notObs[lang]}</p>
        <div className="flex flex-wrap gap-x-6 gap-y-1">
          <a href={SOURCE} className="text-mute underline underline-offset-2">
            {w.source[lang]}
          </a>
          <span>{w.license[lang]}</span>
          <span>© 2026 SEVENTHWELL</span>
        </div>
      </footer>
    </div>
  );
}
