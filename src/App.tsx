import { useCallback, useEffect, useRef, useState } from "react";
import { getLoad, getReport, getSelf, getSettings, getUpdate, lookNow, onLookFailed, onReport, onUpdate, reportFonts, saveBaseline, setSettings } from "./backend";
import { Checklist } from "./views/Checklist";
import { ChangesView, DetailsView, FixView, SettingsView, TimelineView } from "./views/Pages";
import { CrashView, SelfCheckView } from "./views/Own";
import { LoadPage } from "./views/Load";
import { showsNotice, UpdateNotice, UpdatePage } from "./views/Update";
import { t } from "./i18n";
import type { Finding, LoadView, Report, SelfReport, Settings, UpdateView } from "./types";
import { Button } from "./ui";

export type View =
  | { name: "checklist" }
  | { name: "fix"; finding: Finding }
  | { name: "changes" }
  | { name: "timeline" }
  | { name: "settings"; review?: boolean }
  | { name: "details" }
  | { name: "load" }
  | { name: "update" }
  | { name: "crash" }
  | { name: "selfcheck" };

/** The built-in fonts: three weights each of the Latin and the Japanese face. */
const FONTS: [string, string][] = [400, 500, 600].flatMap((weight): [string, string][] => [
  [`${weight} 16px "IBM Plex Sans"`, "Aa"],
  [`${weight} 16px "IBM Plex Sans JP"`, "あ"],
]);

/** How many of the built-in fonts the window could load. */
async function countFonts(): Promise<number> {
  const loaded = await Promise.all(FONTS.map(([font, text]) => document.fonts.load(font, text).then((faces) => faces.length > 0, () => false)));
  return loaded.filter(Boolean).length;
}

export function App() {
  const [report, setReport] = useState<Report | null>(null);
  const [settings, setSettingsState] = useState<Settings | null>(null);
  const [own, setOwn] = useState<SelfReport | null>(null);
  const [pcLoad, setPcLoad] = useState<LoadView | null>(null);
  const [update, setUpdate] = useState<UpdateView | null>(null);
  const [view, setView] = useState<View>({ name: "checklist" });
  // The first read failed: nothing to show yet.
  const [error, setError] = useState<string | null>(null);
  // Saving the baseline or the settings failed: what was read is still there to go back to.
  const [notSaved, setNotSaved] = useState<string | null>(null);
  const failed = useRef(false);
  failed.current = error !== null;

  const load = useCallback(() => {
    setError(null);
    // null: the first look is still running. Its report arrives through onReport.
    getReport().then((r) => r && setReport(r), (e: unknown) => setError(String(e)));
    // The settings do not wait for the report: the language is chosen even while no look has worked.
    getSettings()
      .then((s) => {
        if (s.language_chosen) return setSettingsState(s);
        // First run: start in the system's language. It can be changed in Settings.
        const language = navigator.language.toLowerCase().startsWith("ja") ? "ja" : "en";
        return setSettings({ ...s, language, language_chosen: true }).then(setSettingsState, () => {
          // Not saved (the self-check says why): use it for now, and choose again next time.
          setSettingsState({ ...s, language });
        });
      })
      .catch((e: unknown) => setError(String(e)));
  }, []);

  // Livecanary's own state. If it cannot be fetched, the checklist is still shown.
  const loadOwn = useCallback(() => {
    getSelf().then(setOwn, () => undefined);
  }, []);

  // The graphs of the PC. Read again after every look; if they cannot be fetched, they are not shown.
  const loadLoad = useCallback(() => {
    getLoad().then(setPcLoad, () => undefined);
  }, []);

  // New versions. If this cannot be fetched, nothing about updates is shown.
  const loadUpdate = useCallback(() => {
    getUpdate().then(setUpdate, () => undefined);
  }, []);

  useEffect(() => {
    loadLoad();
    loadUpdate();
    const stopUpdate = onUpdate(loadUpdate);
    // No look has worked yet: ask again, so that the window says so instead of "Reading…".
    const stopFailed = onLookFailed(load);
    // The self-check needs to know whether the built-in fonts arrived.
    void countFonts()
      .then(reportFonts)
      .then(loadOwn, loadOwn);
    const stop = onReport((next) => {
      setReport(next);
      // Reports keep coming every few seconds: if the first read failed, each one is a chance to try again.
      if (failed.current) load();
      loadOwn();
      loadLoad();
      loadUpdate();
    });
    // Read once the window listens, so that a report sent in between is not missed.
    void Promise.all([stop, stopFailed]).then(load, load);
    return () => {
      void stop.then((off) => off());
      void stopUpdate.then((off) => off());
      void stopFailed.then((off) => off());
    };
  }, [load, loadOwn, loadLoad, loadUpdate]);

  const lang = settings?.language ?? "en";
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  if (error) {
    return (
      <div className="flex min-h-full flex-col items-start gap-3 p-5">
        <h1 className="m-0 text-[22px] leading-tight font-semibold">{t(lang, "failed")}</h1>
        <p className="m-0 text-[13px] break-all text-mute">{error}</p>
        <Button onClick={load}>{t(lang, "retry")}</Button>
      </div>
    );
  }
  if (notSaved) {
    return (
      <div className="flex min-h-full flex-col items-start gap-3 p-5">
        <h1 className="m-0 text-[22px] leading-tight font-semibold">{t(lang, "notSaved")}</h1>
        <p className="m-0 text-[13px] break-all text-mute">{notSaved}</p>
        <Button onClick={() => setNotSaved(null)}>{t(lang, "back")}</Button>
      </div>
    );
  }
  if (!report || !settings) {
    return <div className="p-5 text-sm text-mute">{t(lang, "loading")}</div>;
  }

  const back = () => {
    loadOwn();
    setView({ name: "checklist" });
  };
  const keepBaseline = () =>
    saveBaseline()
      .then(setReport)
      .catch((e: unknown) => setNotSaved(String(e)));
  const change = (next: Settings) =>
    setSettings(next)
      .then(setSettingsState)
      .then(loadUpdate)
      .catch((e: unknown) => setNotSaved(String(e)));
  const askNow = () => {
    lookNow().then(setUpdate, loadUpdate);
  };

  switch (view.name) {
    case "fix":
      return <FixView lang={lang} finding={view.finding} onBack={back} />;
    case "changes":
      return <ChangesView lang={lang} report={report} onBack={back} onKeep={keepBaseline} />;
    case "timeline":
      return <TimelineView lang={lang} onBack={back} />;
    case "settings":
      return (
        <SettingsView
          lang={lang}
          settings={settings}
          crashRecords={own?.crash_records ?? 0}
          update={update}
          onLookNow={askNow}
          go={setView}
          onChange={(next) => void change({ ...next, language_chosen: true })}
          onBack={() => {
            // Opened from the self-check to review settings that came from a copy: going
            // back saves what was reviewed, so the copy is no longer what is in use.
            if (view.review) void change(settings).then(back);
            else back();
          }}
        />
      );
    case "crash":
      return <CrashView lang={lang} onBack={back} />;
    case "selfcheck":
      return own ? <SelfCheckView lang={lang} check={own.check} go={setView} onBack={back} /> : <div className="p-5 text-sm text-mute">{t(lang, "loading")}</div>;
    case "details":
      return <DetailsView lang={lang} report={report} onBack={back} />;
    case "load":
      return <LoadPage lang={lang} view={pcLoad} onBack={back} />;
    case "update":
      return <UpdatePage lang={lang} view={update} onBack={back} />;
    default:
      return (
        <Checklist
          lang={lang}
          report={report}
          load={pcLoad}
          notices={own?.notices ?? []}
          update={
            showsNotice(update) ? (
              <UpdateNotice lang={lang} view={update} settings={settings} onChange={(next) => void change(next)} onOpen={() => setView({ name: "update" })} />
            ) : undefined
          }
          go={setView}
          onSaveBaseline={keepBaseline}
        />
      );
  }
}
