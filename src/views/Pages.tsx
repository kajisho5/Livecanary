import { Fragment, useEffect, useState } from "react";
import type { View } from "../App";
import { getTimeline, openSource, openTarget } from "../backend";
import { clock, day, dayAndClock, t } from "../i18n";
import type { Finding, Lang, Report, Settings, TimelineEvent, UpdateView } from "../types";
import { UpdateSettings } from "./Update";
import { statusLabel } from "../i18n";
import { Button, Chip, Glyph, Heading, Page, TextLink } from "../ui";

export function FixView({ lang, finding, onBack }: { lang: Lang; finding: Finding; onBack: () => void }) {
  const target = finding.open;
  return (
    <Page
      back={t(lang, "back")}
      onBack={onBack}
      title={finding.title[lang]}
      lead={finding.message[lang]}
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
      {finding.names.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {finding.names.map((name) => (
            <Chip key={name}>{name}</Chip>
          ))}
        </div>
      )}
      {finding.fix.length > 0 && (
        <ol className="m-0 flex list-none flex-col gap-[18px] p-0">
          {finding.fix.map((step, i) => (
            <li key={i} className="flex gap-3">
              <span className="flex size-[26px] shrink-0 items-center justify-center rounded-full text-sm font-semibold tabular-nums shadow-[inset_0_0_0_1.5px_var(--color-ink)]">
                {i + 1}
              </span>
              <span className="pt-0.5 text-base leading-normal">{step[lang]}</span>
            </li>
          ))}
        </ol>
      )}
      <div className="flex grow flex-col gap-3">
        {finding.fix.length > 0 && <p className="m-0 text-sm leading-normal text-mute">{t(lang, "youDoThis")}</p>}
        {finding.stale && <p className="m-0 text-sm leading-normal text-mute">{t(lang, "staleRule")}</p>}
        {target && (
          <div>
            <Button onClick={() => void openTarget(target)}>{t(lang, "openSettings")}</Button>
          </div>
        )}
        <div className="flex flex-col">
          {finding.sources.map((url) => (
            <TextLink key={url} onClick={() => void openSource(url)}>
              <span className="break-all">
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
      title={summary}
      lead={`${t(lang, "changesKicker")} ${since}`}
      footer={<span>{t(lang, "baselineLocal")}</span>}
    >
      {changes.map((c, i) => (
        <div key={`${c.key}-${i}`} className="flex gap-3 border-t border-edge pt-4">
          <Glyph status={c.level === "info" ? "clear" : "check"} lang={lang} size={22} />
          <div className="flex min-w-0 flex-col gap-1.5">
            <div className="text-[15px] leading-snug font-semibold">{c.title[lang]}</div>
            <dl className="m-0 grid grid-cols-[44px_minmax(0,1fr)] gap-y-0.5 text-[13px] leading-normal text-mute">
              <dt>{t(lang, "was")}</dt>
              <dd className="m-0 break-all">{c.was}</dd>
              <dt>{t(lang, "now")}</dt>
              <dd className="m-0 break-all text-ink">{c.now}</dd>
            </dl>
          </div>
        </div>
      ))}
      <div className="flex grow flex-col gap-3">
        {changes.length === 0 && <p className="m-0 text-sm text-mute">{t(lang, "noChanges")}</p>}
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
      title={t(lang, "timelineTitle")}
      footer={<span>{t(lang, "keptLocal")}</span>}
    >
      {error && <p className="m-0 text-[13px] break-all text-mute">{error}</p>}
      {events && events.length === 0 && <p className="m-0 text-sm text-mute">{t(lang, "timelineEmpty")}</p>}
      {newestFirst.map((e, i) => (
        <Fragment key={`${e.at}-${i}`}>
          {/* The record keeps 30 days: each day starts with its date, so 21:14 today is not 21:14 yesterday. */}
          {(i === 0 || day(e.at, lang) !== day(newestFirst[i - 1].at, lang)) && <Section>{day(e.at, lang)}</Section>}
          <div className="flex items-start gap-3 border-t border-edge pt-3">
            <div className="w-11 shrink-0 pt-px text-sm text-mute tabular-nums" title={e.at}>
              {clock(e.at)}
            </div>
            <div className="flex min-w-0 grow flex-col items-start gap-1.5 text-[15px] leading-snug">
              <span className={e.level === "info" ? "" : "font-semibold"}>{e.text[lang]}</span>
              {e.level === "critical" && <Chip tone="red">{statusLabel.alert[lang]}</Chip>}
              {e.level === "warn" && <Chip tone="amber">{statusLabel.check[lang]}</Chip>}
              {e.clue && (
                <span className="text-sm leading-normal text-mute">
                  {t(lang, "clue")}: {e.clue[lang]}
                </span>
              )}
            </div>
          </div>
        </Fragment>
      ))}
    </Page>
  );
}

function Section({ children }: { children: string }) {
  return <Heading>{children}</Heading>;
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
    <label className="flex min-h-11 cursor-pointer items-start gap-3">
      <input
        type={type}
        name={name}
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
        className="mt-0.5 size-5 shrink-0 accent-ink"
      />
      <span className="flex flex-col gap-0.5">
        <span className="text-[15px] font-semibold">{label}</span>
        <span className="text-sm leading-normal text-mute">{sub}</span>
      </span>
    </label>
  );
}

export function SettingsView({
  lang,
  settings,
  crashRecords,
  update,
  onLookNow,
  go,
  onChange,
  onBack,
}: {
  lang: Lang;
  settings: Settings;
  /** undefined when it could not be read: then no number is shown. */
  crashRecords: number | undefined;
  update: UpdateView | null;
  onLookNow: () => void;
  go: (v: View) => void;
  onChange: (next: Settings) => void;
  onBack: () => void;
}) {
  return (
    <Page back={t(lang, "back")} onBack={onBack} title={t(lang, "settings")} footer={<span>{t(lang, "readOnly")}</span>}>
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
      <Choice
        type="checkbox"
        name="quietObsOpen"
        checked={settings.quiet_while_obs_open}
        onChange={(quiet_while_obs_open) => onChange({ ...settings, quiet_while_obs_open })}
        label={t(lang, "quietObsOpen")}
        sub={t(lang, "quietObsOpenSub")}
      />
      <UpdateSettings
        lang={lang}
        view={update}
        settings={settings}
        onChange={onChange}
        onLookNow={onLookNow}
        onOpen={() => go({ name: "update" })}
        choice={(checked, onToggle) => (
          <Choice type="checkbox" name="updates" checked={checked} onChange={onToggle} label={t(lang, "checkUpdates")} sub={t(lang, "checkUpdatesSub")} />
        )}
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
      <div className="flex items-center justify-between gap-3">
        <label htmlFor="lang" className="text-[15px] font-semibold">
          {t(lang, "language")}
        </label>
        <select
          id="lang"
          value={settings.language}
          onChange={(e) => onChange({ ...settings, language: e.target.value === "ja" ? "ja" : "en" })}
          className="min-h-11 rounded-full border-[1.5px] border-faint bg-well px-4 text-[15px] text-ink"
        >
          <option value="en">English</option>
          <option value="ja">日本語</option>
        </select>
      </div>
      <Section>{t(lang, "trouble")}</Section>
      <div className="flex flex-col">
        <TextLink onClick={() => go({ name: "crash" })}>
          {t(lang, "crashLink")}
          {crashRecords !== undefined && (lang === "ja" ? `（${crashRecords}件）` : ` (${crashRecords})`)}
        </TextLink>
        <TextLink onClick={() => go({ name: "selfcheck" })}>{t(lang, "selfLink")}</TextLink>
      </div>
      <p className="m-0 grow border-t border-edge pt-4 text-sm leading-normal text-mute">{t(lang, "thirdParty")}</p>
    </Page>
  );
}

export function DetailsView({ lang, report, onBack }: { lang: Lang; report: Report; onBack: () => void }) {
  const used = report.devices.filter((d) => d.used_by_obs);
  const other = report.devices.filter((d) => !d.used_by_obs);
  // An empty list read from the PC is "none"; a list that could not be read is not.
  const listRead = !report.unknown.some((u) => u.key === "devices");
  const list = (devices: typeof used) =>
    !listRead && devices.length === 0 ? (
      <p className="m-0 text-sm text-mute">{t(lang, "listNotRead")}</p>
    ) : devices.length === 0 ? (
      <p className="m-0 text-sm text-mute">{t(lang, "nothingHere")}</p>
    ) : (
      devices.map((d) => (
        <div key={d.id + d.name} className="flex flex-col gap-0.5">
          <span className="text-[15px] font-semibold">{d.name}</span>
          <span className="text-[13px] text-mute">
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
      title={t(lang, "details")}
      lead={dayAndClock(report.generated_at, lang)}
      footer={<span>{t(lang, "readOnly")}</span>}
    >
      <Section>{t(lang, "devicesUsed")}</Section>
      {list(used)}
      <Section>{t(lang, "notRead")}</Section>
      {report.unknown.length === 0 ? (
        <p className="m-0 text-sm text-mute">{t(lang, "nothingHere")}</p>
      ) : (
        report.unknown.map((u) => (
          <div key={u.key} className="flex flex-col gap-0.5">
            <span className="text-[15px] font-semibold break-all">{u.key}</span>
            <span className="text-[13px] leading-normal text-mute">{u.why}</span>
          </div>
        ))
      )}
      <Section>{t(lang, "devicesOther")}</Section>
      {list(other)}
    </Page>
  );
}
