import { useCallback, useEffect, useState } from "react";
import { getReport, getSettings, onReport, saveBaseline, setSettings } from "./backend";
import { Checklist } from "./views/Checklist";
import { ChangesView, DetailsView, FixView, SettingsView, TimelineView } from "./views/Pages";
import { t } from "./i18n";
import type { Finding, Report, Settings } from "./types";
import { Button } from "./ui";

export type View =
  | { name: "checklist" }
  | { name: "fix"; finding: Finding }
  | { name: "changes" }
  | { name: "timeline" }
  | { name: "settings" }
  | { name: "details" };

export function App() {
  const [report, setReport] = useState<Report | null>(null);
  const [settings, setSettingsState] = useState<Settings | null>(null);
  const [view, setView] = useState<View>({ name: "checklist" });
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    setError(null);
    Promise.all([getReport(), getSettings()])
      .then(([r, s]) => {
        setReport(r);
        if (s.language_chosen) return setSettingsState(s);
        // First run: start in the system's language. It can be changed in Settings.
        const language = navigator.language.toLowerCase().startsWith("ja") ? "ja" : "en";
        return setSettings({ ...s, language, language_chosen: true }).then(setSettingsState);
      })
      .catch((e: unknown) => setError(String(e)));
  }, []);

  useEffect(() => {
    load();
    const stop = onReport(setReport);
    return () => void stop.then((off) => off());
  }, [load]);

  const lang = settings?.language ?? "en";
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  if (error) {
    return (
      <div className="flex min-h-full flex-col items-start gap-3 p-5">
        <h1 className="m-0 text-lg font-bold">{t(lang, "failed")}</h1>
        <p className="m-0 font-mono text-xs break-all text-ink-soft">{error}</p>
        <Button onClick={load}>{t(lang, "retry")}</Button>
      </div>
    );
  }
  if (!report || !settings) {
    return <div className="p-5 font-mono text-xs text-ink-soft">{t(lang, "loading")}</div>;
  }

  const back = () => setView({ name: "checklist" });
  const keepBaseline = () =>
    saveBaseline()
      .then(setReport)
      .catch((e: unknown) => setError(String(e)));
  const change = (next: Settings) =>
    setSettings(next)
      .then(setSettingsState)
      .catch((e: unknown) => setError(String(e)));

  switch (view.name) {
    case "fix":
      return <FixView lang={lang} finding={view.finding} onBack={back} />;
    case "changes":
      return <ChangesView lang={lang} report={report} onBack={back} onKeep={keepBaseline} />;
    case "timeline":
      return <TimelineView lang={lang} onBack={back} />;
    case "settings":
      return <SettingsView lang={lang} settings={settings} onChange={(next) => void change({ ...next, language_chosen: true })} onBack={back} />;
    case "details":
      return <DetailsView lang={lang} report={report} onBack={back} />;
    default:
      return <Checklist lang={lang} report={report} go={setView} onSaveBaseline={keepBaseline} />;
  }
}
