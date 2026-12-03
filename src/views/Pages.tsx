import { useEffect, useState } from "react";
import { getTimeline, openSource, openTarget } from "../backend";
import { clock, dayAndClock, t } from "../i18n";
import type { Finding, Lang, Report, Settings, TimelineEvent } from "../types";
import { Button, Kicker, Page, Tag, TextLink } from "../ui";

export function FixView({ lang, finding, onBack }: { lang: Lang; finding: Finding; onBack: () => void }) {
  const target = finding.open;
  return (
    <Page
      back={t(lang, "back")}
      onBack={onBack}
      kicker={t(lang, "howToFixKicker")}
      title={finding.title[lang]}
      lead={finding.message[lang]}
      tint={finding.level === "info" ? "" : "bg-check-tint"}
      footer={
        <>
          <span>
            {t(lang, "checked")} {finding.checked}
          </span>
          <span className="truncate">
            {t(lang, "rule")} {finding.rule_id}
          </span>
        </>
      }
    >
      {finding.fix.length > 0 && (
        <ol className="m-0 list-none p-0">
          {finding.fix.map((step, i) => (
            <li key={i} className="flex gap-3 border-b-[1.5px] border-ink px-5 py-3">
              <span className="w-5 shrink-0 pt-0.5 font-mono text-xs">{i + 1}</span>
              <span className="text-[15px] leading-normal">{step[lang]}</span>
            </li>
          ))}
        </ol>
      )}
      <div className="flex grow flex-col gap-3 px-5 py-4">
        {finding.fix.length > 0 && <p className="m-0 text-[13px] leading-relaxed text-ink-soft">{t(lang, "youDoThis")}</p>}
        {finding.stale && <p className="m-0 text-[13px] leading-relaxed text-ink-soft">{t(lang, "staleRule")}</p>}
        {target && (
          <div>
            <Button onClick={() => void openTarget(target)}>{t(lang, "openSettings")}</Button>
          </div>
        )}
        <div className="flex flex-col">
          {finding.sources.map((url) => (
            <TextLink key={url} onClick={() => void openSource(url)}>
              <span className="break-all text-left">
                {t(lang, "source")}: {new URL(url).hostname}
              </span>
            </TextLink>
          ))}
        </div>
      </div>
    </Page>
  );
}

export function ChangesView({
  lang,
  report,
  onBack,
  onKeep,
}: {
  lang: Lang;
  report: Report;
  onBack: () => void;
  onKeep: () => void;
}) {
  const changes = report.rows.find((r) => r.id === "changes")?.changes ?? [];
  const since = report.baseline_at ? dayAndClock(report.baseline_at, lang) : "—";
  const summary = report.rows.find((r) => r.id === "changes")?.summary[lang] ?? "";
  return (
    <Page
      back={t(lang, "back")}
      onBack={onBack}
      kicker={`${t(lang, "changesKicker")} ${since}`}
      title={summary}
      tint={changes.some((c) => c.level !== "info") ? "bg-check-tint" : ""}
      footer={<span>{t(lang, "baselineLocal")}</span>}
    >
      {changes.map((c) => (
        <div key={c.key} className="flex flex-col gap-1.5 border-b-[1.5px] border-ink px-5 py-3">
          <Tag>{c.level === "info" ? "INFO" : "CHECK"}</Tag>
          <div className="text-[15px] leading-snug font-semibold">{c.title[lang]}</div>
          <dl className="m-0 grid grid-cols-[44px_minmax(0,1fr)] gap-y-0.5 text-[13px] leading-normal text-ink-soft">
            <dt className="pt-0.5 font-mono text-[11px]">{t(lang, "was")}</dt>
            <dd className="m-0 break-all">{c.was}</dd>
            <dt className="pt-0.5 font-mono text-[11px]">{t(lang, "now")}</dt>
            <dd className="m-0 break-all">{c.now}</dd>
          </dl>
        </div>
      ))}
      <div className="flex grow flex-col gap-3 px-5 py-4">
        {changes.length === 0 && <p className="m-0 text-[13px] text-ink-soft">{t(lang, "noChanges")}</p>}
        <div>
          <Button variant="outline" onClick={onKeep}>
            {t(lang, "keepAsBaseline")}
          </Button>
        </div>
      </div>
    </Page>
  );
}

export function TimelineView({ lang, onBack }: { lang: Lang; onBack: () => void }) {
  const [events, setEvents] = useState<TimelineEvent[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    getTimeline()
      .then(setEvents)
      .catch((e: unknown) => setError(String(e)));
  }, []);
  const newestFirst = events ? [...events].reverse() : [];
  return (
    <Page
      back={t(lang, "back")}
      onBack={onBack}
      kicker={t(lang, "timelineKicker")}
      title={t(lang, "timelineTitle")}
      footer={<span>{t(lang, "keptLocal")}</span>}
    >
      {error && <p className="m-0 px-5 py-3 font-mono text-xs break-all">{error}</p>}
      {events && events.length === 0 && <p className="m-0 px-5 py-3 text-[13px] text-ink-soft">{t(lang, "timelineEmpty")}</p>}
      {newestFirst.map((e, i) => (
        <div
          key={`${e.at}-${i}`}
          className={`flex items-baseline gap-3 border-b-[1.5px] border-ink px-5 py-3 ${e.level === "critical" ? "bg-alert-tint" : ""}`}
        >
          <div className="w-11 shrink-0 font-mono text-xs" title={e.at}>
            {clock(e.at)}
          </div>
          <div className="flex min-w-0 grow flex-col gap-1.5 text-sm leading-snug">
            <span>{e.text[lang]}</span>
            {e.level === "critical" && <Tag>ALERT</Tag>}
            {e.level === "warn" && <Tag>CHECK</Tag>}
            {e.clue && (
              <span className="text-[13px] leading-relaxed text-ink-soft">
                <span className="font-mono text-[11px]">{t(lang, "clue")} </span>
                {e.clue[lang]}
              </span>
            )}
          </div>
        </div>
      ))}
    </Page>
  );
}

function Section({ children }: { children: string }) {
  return (
    <div className="border-b-[1.5px] border-ink bg-quiet px-5 py-2.5">
      <Kicker>{children}</Kicker>
    </div>
  );
}

function Choice({
  type,
  name,
  checked,
  onChange,
  label,
  sub,
}: {
  type: "radio" | "checkbox";
  name: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  sub: string;
}) {
  return (
    <label className="flex min-h-11 cursor-pointer items-start gap-3 border-b-[1.5px] border-ink px-5 py-3">
      <input
        type={type}
        name={name}
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
        className="mt-0.5 size-5 shrink-0 accent-ink"
      />
      <span className="flex flex-col gap-0.5">
        <span className="text-[15px] font-semibold">{label}</span>
        <span className="text-[13px] leading-normal text-ink-soft">{sub}</span>
      </span>
    </label>
  );
}

export function SettingsView({
  lang,
  settings,
  onChange,
  onBack,
}: {
  lang: Lang;
  settings: Settings;
  onChange: (next: Settings) => void;
  onBack: () => void;
}) {
  return (
    <Page back={t(lang, "back")} onBack={onBack} kicker="LIVECANARY" title={t(lang, "settings")} footer={<span>{t(lang, "readOnly")}</span>}>
      <Section>{t(lang, "whileLive")}</Section>
      <Choice
        type="radio"
        name="live"
        checked={!settings.show_alerts_while_live}
        onChange={() => onChange({ ...settings, show_alerts_while_live: false })}
        label={t(lang, "trayOnly")}
        sub={t(lang, "trayOnlySub")}
      />
      <Choice
        type="radio"
        name="live"
        checked={settings.show_alerts_while_live}
        onChange={() => onChange({ ...settings, show_alerts_while_live: true })}
        label={t(lang, "alsoAlerts")}
        sub={t(lang, "alsoAlertsSub")}
      />
      <Section>{t(lang, "general")}</Section>
      <Choice
        type="checkbox"
        name="autostart"
        checked={settings.autostart}
        onChange={(autostart) => onChange({ ...settings, autostart })}
        label={t(lang, "autostart")}
        sub={t(lang, "autostartSub")}
      />
      <div className="flex items-center justify-between gap-3 border-b-[1.5px] border-ink px-5 py-3">
        <label htmlFor="lang" className="text-[15px] font-semibold">
          {t(lang, "language")}
        </label>
        <select
          id="lang"
          value={settings.language}
          onChange={(e) => onChange({ ...settings, language: e.target.value === "ja" ? "ja" : "en" })}
          className="min-h-11 rounded-none border-[1.5px] border-ink bg-paper px-3 text-[15px]"
        >
          <option value="en">English</option>
          <option value="ja">日本語</option>
        </select>
      </div>
      <p className="m-0 grow px-5 py-4 text-[13px] leading-relaxed text-ink-soft">{t(lang, "thirdParty")}</p>
    </Page>
  );
}

export function DetailsView({ lang, report, onBack }: { lang: Lang; report: Report; onBack: () => void }) {
  const used = report.devices.filter((d) => d.used_by_obs);
  const other = report.devices.filter((d) => !d.used_by_obs);
  const list = (devices: typeof used) =>
    devices.length === 0 ? (
      <p className="m-0 border-b-[1.5px] border-ink px-5 py-3 text-[13px] text-ink-soft">{t(lang, "nothingHere")}</p>
    ) : (
      devices.map((d) => (
        <div key={d.id + d.name} className="flex flex-col gap-0.5 border-b-[1.5px] border-ink px-5 py-2.5">
          <span className="text-sm font-semibold">{d.name}</span>
          <span className="font-mono text-[11px] text-ink-soft">
            {d.class}
            {d.driver_version ? ` / ${t(lang, "driver")} ${d.driver_version}` : ""}
          </span>
        </div>
      ))
    );
  return (
    <Page
      back={t(lang, "back")}
      onBack={onBack}
      kicker={t(lang, "detailsKicker")}
      title={dayAndClock(report.generated_at, lang)}
      footer={<span>{t(lang, "readOnly")}</span>}
    >
      <Section>{t(lang, "devicesUsed")}</Section>
      {list(used)}
      <Section>{t(lang, "notRead")}</Section>
      {report.unknown.length === 0 ? (
        <p className="m-0 border-b-[1.5px] border-ink px-5 py-3 text-[13px] text-ink-soft">{t(lang, "nothingHere")}</p>
      ) : (
        report.unknown.map((u) => (
          <div key={u.key} className="flex flex-col gap-0.5 border-b-[1.5px] border-ink px-5 py-2.5">
            <span className="font-mono text-xs">{u.key}</span>
            <span className="text-[13px] leading-normal text-ink-soft">{u.why}</span>
          </div>
        ))
      )}
      <Section>{t(lang, "devicesOther")}</Section>
      {list(other)}
    </Page>
  );
}
