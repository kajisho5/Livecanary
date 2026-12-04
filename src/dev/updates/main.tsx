// Design mock-ups for updates and resilience. Not part of the app: this page is opened only
// during development, at /src/dev/updates/index.html?screen=<name>&lang=ja, and nothing here is
// imported by the app. Nothing on these screens works; they show the look and the wording only.
// Every version number, date, size and device name is made up.
//
// Screens: notice, live, first, update, updating, major, back, rolledback, crashed, damaged,
// settings, crash, selfcheck. Plan B (only say that a version is out): b-notice, b-first,
// b-update, b-major, b-settings.

import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "../../index.css";
import { clock, headline, rowName, t } from "../../i18n";
import type { Lang, Report, RowStatus } from "../../types";
import { Button, Chip, Footer, Heading, Hero, Page, Station, TextLink, TopBar } from "../../ui";
import { report as previewReport } from "../preview";
import { m, type MockWord } from "./words";

const params = new URLSearchParams(window.location.search);
const screen = params.get("screen") ?? "notice";
const lang: Lang = params.get("lang") === "ja" ? "ja" : "en";
document.documentElement.lang = lang;

const nothing = () => undefined;

/** The checklist with every row clear, so that only the new parts stand out. */
const clearReport = (): Report => {
  const r = previewReport();
  return { ...r, state: "clear", live: false, rows: r.rows.map((row) => (row.status === "check" ? { ...row, status: "clear", findings: [], changes: [] } : row)) };
};

/** One quiet line under the top strip. No colour: a new version is not a problem. */
function NoticeLine({ title, sub, children }: { title: string; sub: string; children: ReactNode }) {
  return (
    <div className="mx-5 flex flex-col gap-2.5 border-y border-edge py-3.5">
      <div className="flex flex-col gap-0.5">
        <div className="text-[15px] leading-snug font-semibold">{title}</div>
        <div className="text-sm leading-normal text-mute">{sub}</div>
      </div>
      <div className="flex flex-wrap gap-2">{children}</div>
    </div>
  );
}

/** A stop about Livecanary itself. It is put first on the line, and only when there is one. */
type Own = { title: MockWord; text: MockWord; action: MockWord };

function MockChecklist({ live, notice, own }: { live?: boolean; notice?: ReactNode; own?: Own }) {
  const report = { ...clearReport(), live: live ?? false };
  const rows = report.rows;
  return (
    <div className="flex min-h-full flex-col">
      <TopBar
        right={<div className={`text-sm whitespace-nowrap ${report.live ? "font-semibold text-red" : "text-mute"}`}>{t(lang, report.live ? "live" : "notLive")}</div>}
      />
      {notice}
      <main className={`flex grow flex-col gap-[22px] px-5 pb-4 ${notice ? "pt-5" : "pt-2"}`}>
        <Hero sub={own ? undefined : `${t(lang, "checkedAt")} ${clock(report.generated_at)}`}>{headline(lang, own ? "check" : "clear", 1)}</Hero>
        <div>
          {own && (
            <Station status="check" lang={lang} title={m(lang, own.title)} first>
              <p className="m-0 text-sm leading-normal text-mute">{m(lang, own.text)}</p>
              <div>
                <Button onClick={nothing}>{m(lang, own.action)}</Button>
              </div>
            </Station>
          )}
          {rows.map((row, index) => (
            <Station
              key={row.id}
              status={row.status}
              lang={lang}
              title={rowName[row.id][lang]}
              sub={row.summary[lang]}
              first={!own && index === 0}
              last={index === rows.length - 1}
            />
          ))}
        </div>
        <div className="mt-auto flex flex-col gap-1 text-[13px] leading-normal text-mute">
          <div>
            {t(lang, "rules")} {report.rules_date}
          </div>
          <nav className="flex flex-wrap gap-x-5">
            <TextLink onClick={nothing}>{t(lang, "timeline")}</TextLink>
            <TextLink onClick={nothing}>{t(lang, "details")}</TextLink>
            <TextLink onClick={nothing}>{t(lang, "settings")}</TextLink>
          </nav>
        </div>
      </main>
      <Footer>
        <span className="whitespace-nowrap">OBS Studio {report.obs_version}</span>
        <span>{t(lang, "notGuarantee")}</span>
      </Footer>
    </div>
  );
}

function Steps({ steps }: { steps: MockWord[] }) {
  return (
    <ol className="m-0 flex list-none flex-col gap-4 p-0">
      {steps.map((step, i) => (
        <li key={step} className="flex gap-3">
          <span className="flex size-[26px] shrink-0 items-center justify-center rounded-full text-sm font-semibold tabular-nums shadow-[inset_0_0_0_1.5px_var(--color-ink)]">
            {i + 1}
          </span>
          <span className="pt-0.5 text-[15px] leading-normal">{m(lang, step)}</span>
        </li>
      ))}
    </ol>
  );
}

function Plain({ children }: { children: ReactNode }) {
  return <p className="m-0 text-[15px] leading-normal">{children}</p>;
}

function Quiet({ children }: { children: ReactNode }) {
  return <p className="m-0 text-sm leading-normal text-mute">{children}</p>;
}

function UpdateScreen({ downloading }: { downloading?: boolean }) {
  return (
    <Page
      back={t(lang, "back")}
      onBack={nothing}
      title={m(lang, "readyTitle")}
      lead={m(lang, "readyLead")}
      footer={
        <>
          <span>{m(lang, "nothingSent")}</span>
          <span>{m(lang, "neverAlone")}</span>
        </>
      }
    >
      <Heading>{m(lang, "whatsNew")}</Heading>
      <Plain>{m(lang, "new1")}</Plain>
      <Plain>{m(lang, "new2")}</Plain>
      <Heading>{m(lang, "whatHappens")}</Heading>
      <Steps steps={["step1", "step2", "step3"]} />
      <div className="flex grow flex-col gap-2 pt-1">
        {downloading ? (
          <>
            {/* The line is the progress: solid for what has arrived, dotted for what has not. */}
            <div className="flex items-center" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={63}>
              <div className="h-[3px] w-[63%] bg-ink" />
              <div className="grow border-t-2 border-dotted border-faint" />
            </div>
            <div className="flex items-center justify-between gap-3">
              <span className="text-sm text-mute tabular-nums">{m(lang, "downloading")}</span>
              <Button variant="outline" onClick={nothing}>
                {m(lang, "cancel")}
              </Button>
            </div>
          </>
        ) : (
          <>
            <div>
              <Button onClick={nothing}>{m(lang, "install")}</Button>
            </div>
            <TextLink onClick={nothing}>{m(lang, "notes")}</TextLink>
          </>
        )}
      </div>
    </Page>
  );
}

function MajorScreen() {
  return (
    <Page
      back={t(lang, "back")}
      onBack={nothing}
      title={m(lang, "majorTitle")}
      lead={m(lang, "majorLead")}
      footer={
<span>{m(lang, "staysOn")}</span>
      }
    >
      <Plain>{m(lang, "majorBody")}</Plain>
      <div className="grow">
        <Button onClick={nothing}>{m(lang, "openRelease")}</Button>
      </div>
    </Page>
  );
}

function BackScreen() {
  return (
    <Page
      back={t(lang, "back")}
      onBack={nothing}
      title={m(lang, "backTitle")}
      lead={m(lang, "backLead")}
      footer={
        <>
          <span>{m(lang, "noNetwork")}</span>
          <span>{m(lang, "nothingSent")}</span>
        </>
      }
    >
      <Heading>{m(lang, "whatHappensBack")}</Heading>
      <Steps steps={["backStep1", "backStep2", "backStep3"]} />
      <div className="grow">
        <Button onClick={nothing}>{m(lang, "backDo")}</Button>
      </div>
    </Page>
  );
}

function Check({ checked, label, sub, type = "checkbox" }: { checked: boolean; label: string; sub: string; type?: "checkbox" | "radio" }) {
  return (
    <label className="flex min-h-11 cursor-pointer items-start gap-3">
      <input type={type} checked={checked} onChange={nothing} className="mt-0.5 size-5 shrink-0 accent-ink" />
      <span className="flex flex-col gap-0.5">
        <span className="text-[15px] font-semibold">{label}</span>
        <span className="text-sm leading-normal text-mute">{sub}</span>
      </span>
    </label>
  );
}

function SettingsScreen() {
  return (
    <Page back={t(lang, "back")} onBack={nothing} title={t(lang, "settings")} footer={<span>{t(lang, "readOnly")}</span>}>
      <Heading>{t(lang, "whileLive")}</Heading>
      <Check type="radio" checked label={t(lang, "trayOnly")} sub={t(lang, "trayOnlySub")} />
      <Check type="radio" checked={false} label={t(lang, "alsoAlerts")} sub={t(lang, "alsoAlertsSub")} />
      <Heading>{m(lang, "updates")}</Heading>
      <Check checked label={m(lang, "checkUpdates")} sub={m(lang, "checkUpdatesSub")} />
      <Quiet>{m(lang, "lastChecked")}</Quiet>
      <div>
        <Button variant="outline" onClick={nothing}>
          {m(lang, "checkNow")}
        </Button>
      </div>
      <Heading>{t(lang, "general")}</Heading>
      <Check checked label={t(lang, "autostart")} sub={t(lang, "autostartSub")} />
      <div className="flex items-center justify-between gap-3">
        <span className="text-[15px] font-semibold">{t(lang, "language")}</span>
        <select defaultValue={lang} className="min-h-11 rounded-full border-[1.5px] border-faint bg-well px-4 text-[15px] text-ink">
          <option value="en">English</option>
          <option value="ja">日本語</option>
        </select>
      </div>
      <Heading>{m(lang, "trouble")}</Heading>
      <div className="flex flex-col">
        <TextLink onClick={nothing}>{m(lang, "crashLink")}</TextLink>
        <TextLink onClick={nothing}>{m(lang, "selfLink")}</TextLink>
        <TextLink onClick={nothing}>{m(lang, "backLink")}</TextLink>
      </div>
      <p className="m-0 grow border-t border-edge pt-4 text-sm leading-normal text-mute">{t(lang, "thirdParty")}</p>
    </Page>
  );
}

function CrashScreen() {
  const records: { at: string; version: string; what: MockWord }[] = [
    { at: lang === "ja" ? "12月3日 21:14" : "2026-12-03 21:14", version: "0.5.0", what: "crash1" },
    { at: lang === "ja" ? "11月28日 09:02" : "2026-11-28 09:02", version: "0.4.0", what: "crash2" },
  ];
  return (
    <Page
      back={t(lang, "back")}
      onBack={nothing}
      title={m(lang, "crashTitle")}
      lead={m(lang, "crashLead")}
      footer={
        <>
          <span>{m(lang, "neverSent")}</span>
          <span>{m(lang, "kept30")}</span>
        </>
      }
    >
      {records.map((r) => (
        <div key={r.at} className="flex flex-col gap-1 border-t border-edge pt-3">
          <div className="text-[15px] leading-snug font-semibold">{m(lang, r.what)}</div>
          <div className="text-sm text-mute tabular-nums">
            {r.at} / Livecanary {r.version}
          </div>
        </div>
      ))}
      <Heading>{m(lang, "holds")}</Heading>
      <Quiet>{m(lang, "holds1")}</Quiet>
      <Quiet>{m(lang, "holds2")}</Quiet>
      <Quiet>{m(lang, "holds3")}</Quiet>
      <div className="grow">
        <Button onClick={nothing}>{m(lang, "exportFile")}</Button>
      </div>
    </Page>
  );
}

function SelfCheckScreen() {
  const parts: { status: RowStatus; title: MockWord; sub: MockWord; action?: MockWord }[] = [
    { status: "clear", title: "fonts", sub: "fontsSub" },
    { status: "clear", title: "rulesPart", sub: "rulesSub" },
    { status: "check", title: "settingsFile", sub: "settingsFileSub", action: "confirmSettings" },
    { status: "clear", title: "baselineFile", sub: "readable" },
    { status: "clear", title: "timelineFile", sub: "readable" },
    { status: "clear", title: "dataFolder", sub: "writable" },
    { status: "no_data", title: "updateCheck", sub: "updateCheckSub" },
  ];
  return (
    <Page back={t(lang, "back")} onBack={nothing} title={m(lang, "selfTitle")} lead={m(lang, "selfLead")} footer={<span>{m(lang, "neverSent")}</span>}>
      <div className="grow pb-3">
        {parts.map((p, i) => (
          <Station key={p.title} status={p.status} lang={lang} title={m(lang, p.title)} sub={m(lang, p.sub)} first={i === 0} last={i === parts.length - 1}>
            {p.action && (
              <div>
                <Button onClick={nothing}>{m(lang, p.action)}</Button>
              </div>
            )}
          </Station>
        ))}
      </div>
    </Page>
  );
}

/** Plan B: the page behind "See update". Nothing is downloaded; the release page is opened. */
function BUpdateScreen({ major }: { major?: boolean }) {
  return (
    <Page
      back={t(lang, "back")}
      onBack={nothing}
      title={m(lang, major ? "bMajorTitle" : "bTitle")}
      lead={m(lang, "bLead")}
      footer={
        <>
          <span>{m(lang, "nothingSent")}</span>
          <span>{m(lang, "bNeverDownloads")}</span>
        </>
      }
    >
      {major && <Plain>{m(lang, "bMajor")}</Plain>}
      <Heading>{m(lang, "bHow")}</Heading>
      <ol className="m-0 flex list-none flex-col gap-4 p-0">
        {(["bStep1", "bStep2", "bStep3"] as const).map((step, i) => (
          <li key={step} className="flex gap-3">
            <span className="flex size-[26px] shrink-0 items-center justify-center rounded-full text-sm font-semibold tabular-nums shadow-[inset_0_0_0_1.5px_var(--color-ink)]">
              {i + 1}
            </span>
            <span className="flex min-w-0 flex-col items-start gap-2 pt-0.5 text-[15px] leading-normal">
              {m(lang, step)}
              {step === "bStep1" && <Chip>{m(lang, "bFile").replace("0.8.0", major ? "1.0.0" : "0.8.0")}</Chip>}
            </span>
          </li>
        ))}
      </ol>
      <div className="flex grow flex-col gap-3 pt-1">
        <div>
          <Button onClick={nothing}>{m(lang, "openRelease")}</Button>
        </div>
        <Quiet>{m(lang, "bNotes")}</Quiet>
      </div>
    </Page>
  );
}

function BSettingsScreen() {
  return (
    <Page back={t(lang, "back")} onBack={nothing} title={t(lang, "settings")} footer={<span>{t(lang, "readOnly")}</span>}>
      <Heading>{t(lang, "whileLive")}</Heading>
      <Check type="radio" checked label={t(lang, "trayOnly")} sub={t(lang, "trayOnlySub")} />
      <Check type="radio" checked={false} label={t(lang, "alsoAlerts")} sub={t(lang, "alsoAlertsSub")} />
      <Heading>{m(lang, "updates")}</Heading>
      <Check checked label={m(lang, "checkUpdates")} sub={m(lang, "bCheckSub")} />
      <Quiet>{m(lang, "bLastChecked")}</Quiet>
      <div>
        <Button variant="outline" onClick={nothing}>
          {m(lang, "checkNow")}
        </Button>
      </div>
      <Heading>{t(lang, "general")}</Heading>
      <Check checked label={t(lang, "autostart")} sub={t(lang, "autostartSub")} />
      <div className="flex items-center justify-between gap-3">
        <span className="text-[15px] font-semibold">{t(lang, "language")}</span>
        <select defaultValue={lang} className="min-h-11 rounded-full border-[1.5px] border-faint bg-well px-4 text-[15px] text-ink">
          <option value="en">English</option>
          <option value="ja">日本語</option>
        </select>
      </div>
      <Heading>{m(lang, "trouble")}</Heading>
      <div className="flex flex-col">
        <TextLink onClick={nothing}>{m(lang, "crashLink")}</TextLink>
        <TextLink onClick={nothing}>{m(lang, "selfLink")}</TextLink>
      </div>
      <p className="m-0 grow border-t border-edge pt-4 text-sm leading-normal text-mute">{t(lang, "thirdParty")}</p>
    </Page>
  );
}

function Mock() {
  switch (screen) {
    case "live":
      // A new version exists, but the stream is live: nothing is shown and nothing is asked.
      return <MockChecklist live />;
    case "first":
      return (
        <MockChecklist
          notice={
            <NoticeLine title={m(lang, "firstTitle")} sub={m(lang, "firstSub")}>
              <Button variant="outline" onClick={nothing}>
                {m(lang, "firstOk")}
              </Button>
              <Button variant="outline" onClick={nothing}>
                {m(lang, "firstOff")}
              </Button>
            </NoticeLine>
          }
        />
      );
    case "update":
      return <UpdateScreen />;
    case "updating":
      return <UpdateScreen downloading />;
    case "major":
      return <MajorScreen />;
    case "back":
      return <BackScreen />;
    case "rolledback":
      return <MockChecklist own={{ title: "rolledTitle", text: "rolledText", action: "seeRecord" }} />;
    case "crashed":
      return <MockChecklist own={{ title: "crashedTitle", text: "crashedText", action: "seeRecord" }} />;
    case "damaged":
      return <MockChecklist own={{ title: "damagedTitle", text: "damagedText", action: "seeSelfCheck" }} />;
    case "settings":
      return <SettingsScreen />;
    case "b-notice":
      return (
        <MockChecklist
          notice={
            <NoticeLine title={m(lang, "bAvailable")} sub={m(lang, "bYouHave")}>
              <Button variant="outline" onClick={nothing}>
                {m(lang, "seeUpdate")}
              </Button>
            </NoticeLine>
          }
        />
      );
    case "b-first":
      return (
        <MockChecklist
          notice={
            <NoticeLine title={m(lang, "firstTitle")} sub={m(lang, "bFirstSub")}>
              <Button variant="outline" onClick={nothing}>
                {m(lang, "firstOk")}
              </Button>
              <Button variant="outline" onClick={nothing}>
                {m(lang, "firstOff")}
              </Button>
            </NoticeLine>
          }
        />
      );
    case "b-update":
      return <BUpdateScreen />;
    case "b-major":
      return <BUpdateScreen major />;
    case "b-settings":
      return <BSettingsScreen />;
    case "crash":
      return <CrashScreen />;
    case "selfcheck":
      return <SelfCheckScreen />;
    default:
      return (
        <MockChecklist
          notice={
            <NoticeLine title={m(lang, "available")} sub={m(lang, "youHave")}>
              <Button variant="outline" onClick={nothing}>
                {m(lang, "seeUpdate")}
              </Button>
            </NoticeLine>
          }
        />
      );
  }
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Mock />
  </StrictMode>,
);
