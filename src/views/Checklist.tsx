import type { ReactNode } from "react";
import type { View } from "../App";
import { openSource, openTarget } from "../backend";
import { headline, rowName, statusLabel, t } from "../i18n";
import type { Finding, Lang, Report, Row, RowStatus, State } from "../types";
import { Button, Footer, Kicker, Mark, TextLink } from "../ui";

const band: Record<State, string> = {
  clear: "bg-clear text-ink",
  check: "bg-check text-ink",
  alert: "bg-alert text-paper",
  waiting: "bg-quiet text-ink",
};

const openTint: Partial<Record<RowStatus, string>> = { check: "bg-check-tint", alert: "bg-alert-tint" };

function RowLine({ index, row, lang }: { index: number; row: Row; lang: Lang }) {
  const label =
    row.id === "incidents" && row.status === "clear" ? (lang === "ja" ? "なし" : "NONE") : statusLabel[row.status][lang];
  return (
    <div className="flex items-center gap-3">
      <div className="w-5 shrink-0 font-mono text-xs">{String(index + 1).padStart(2, "0")}</div>
      <div className="flex min-w-0 grow flex-col gap-0.5">
        <div className="text-base font-semibold">{rowName[row.id][lang]}</div>
        {!openTint[row.status] && <div className="text-[13px] leading-snug text-ink-soft">{row.summary[lang]}</div>}
      </div>
      <div className={`font-mono text-xs whitespace-nowrap ${openTint[row.status] ? "font-bold" : ""}`}>{label}</div>
      <Mark status={row.status} />
    </div>
  );
}

function Opened({ title, body, children }: { title: string; body?: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-2 pl-8">
      <div className="text-[17px] leading-snug font-bold">{title}</div>
      {body && <div className="text-sm leading-relaxed text-ink-soft">{body}</div>}
      <div className="flex flex-wrap items-center gap-2">{children}</div>
    </div>
  );
}

function FindingBlock({ finding, lang, go }: { finding: Finding; lang: Lang; go: (v: View) => void }) {
  const target = finding.open;
  return (
    <Opened title={finding.title[lang]} body={finding.message[lang]}>
      {finding.fix.length > 0 && <Button onClick={() => go({ name: "fix", finding })}>{t(lang, "howToFix")}</Button>}
      {target && (
        <Button variant="outline" onClick={() => void openTarget(target)}>
          {t(lang, "openSettings")}
        </Button>
      )}
      {finding.sources[0] && <TextLink onClick={() => void openSource(finding.sources[0])}>{t(lang, "source")}</TextLink>}
    </Opened>
  );
}

function RowBody({ row, lang, go, onSaveBaseline }: { row: Row; lang: Lang; go: (v: View) => void; onSaveBaseline: () => void }) {
  const loud = row.findings.filter((f) => f.level !== "info");
  const quiet = row.findings.filter((f) => f.level === "info");
  const last = row.events[row.events.length - 1];
  return (
    <>
      {loud.map((f) => (
        <FindingBlock key={f.rule_id} finding={f} lang={lang} go={go} />
      ))}
      {row.id === "incidents" && row.status !== "clear" && (
        <Opened title={row.summary[lang]} body={last?.clue?.[lang]}>
          <Button onClick={() => go({ name: "timeline" })}>{t(lang, "seeTimeline")}</Button>
        </Opened>
      )}
      {row.id === "signs" && row.status === "check" && (
        <Opened title={row.summary[lang]}>
          <Button onClick={() => go({ name: "timeline" })}>{t(lang, "seeTimeline")}</Button>
        </Opened>
      )}
      {row.id === "changes" && row.changes.length > 0 && (
        <div className="pl-8">
          {row.status === "check" && <div className="mb-2 text-[17px] leading-snug font-bold">{row.summary[lang]}</div>}
          <Button variant={row.status === "check" ? "solid" : "outline"} onClick={() => go({ name: "changes" })}>
            {t(lang, "seeChanges")}
          </Button>
        </div>
      )}
      {row.id === "changes" && row.status === "no_data" && (
        <div className="pl-8">
          <Button variant="outline" onClick={onSaveBaseline}>
            {t(lang, "saveBaseline")}
          </Button>
        </div>
      )}
      {quiet.map((f) => (
        <button
          key={f.rule_id}
          type="button"
          onClick={() => go({ name: "fix", finding: f })}
          className="ml-8 min-h-11 text-left text-[13px] leading-snug text-ink-soft underline underline-offset-2"
        >
          {f.title[lang]}
        </button>
      ))}
    </>
  );
}

export function Checklist({
  lang,
  report,
  go,
  onSaveBaseline,
}: {
  lang: Lang;
  report: Report;
  go: (v: View) => void;
  onSaveBaseline: () => void;
}) {
  const toCheck = report.rows.filter((r) => r.status === "check" || r.status === "alert").length;
  const kicker = report.live
    ? t(lang, "onAir")
    : report.obs_running || report.obs_version
      ? t(lang, "preflight")
      : t(lang, "obsNotRunning");
  const version = report.obs_version ? ` / OBS STUDIO ${report.obs_version}` : "";
  const used = report.devices.filter((d) => d.used_by_obs).map((d) => d.name);
  const badge = report.state === "alert" ? "border-paper" : "border-ink";
  const liveBadge = report.state === "alert" ? "bg-paper text-alert border-paper" : "bg-ink text-paper border-ink";

  return (
    <div className="flex min-h-full flex-col">
      <header className={`flex items-end justify-between gap-3 px-5 py-4 ${band[report.state]}`}>
        <div className="flex flex-col gap-1">
          <Kicker>
            {kicker}
            {version}
          </Kicker>
          <h1 className="m-0 text-[22px] leading-tight font-bold">{headline(lang, report.state, toCheck)}</h1>
        </div>
        {report.obs_running && (
          <div className={`border-[1.5px] px-2 py-1 font-mono text-[11px] whitespace-nowrap ${report.live ? liveBadge : badge}`}>
            {report.live ? t(lang, "live") : t(lang, "notLive")}
          </div>
        )}
      </header>

      <main className="flex grow flex-col">
        {report.rows.map((row, index) => (
          <section
            key={row.id}
            className={`flex flex-col gap-3 border-b-[1.5px] border-ink px-5 py-3 ${openTint[row.status] ?? ""}`}
          >
            <RowLine index={index} row={row} lang={lang} />
            <RowBody row={row} lang={lang} go={go} onSaveBaseline={onSaveBaseline} />
          </section>
        ))}

        <div className="flex grow flex-col gap-1 px-5 py-3 font-mono text-xs leading-relaxed text-ink-soft">
          {used.length > 0 && (
            <div>
              {t(lang, "noRuleFor")}: {used.join(", ")}
            </div>
          )}
          {report.unknown.length > 0 && (
            <div>
              {report.unknown.length} {t(lang, "couldNotRead")}
            </div>
          )}
          <nav className="mt-auto flex flex-wrap gap-x-2">
            <TextLink onClick={() => go({ name: "timeline" })}>{t(lang, "timeline")}</TextLink>
            <TextLink onClick={() => go({ name: "details" })}>{t(lang, "details")}</TextLink>
            <TextLink onClick={() => go({ name: "settings" })}>{t(lang, "settings")}</TextLink>
          </nav>
        </div>
      </main>

      <Footer>
        <span>{t(lang, "notGuarantee")}</span>
        {report.rules_date && (
          <span className="whitespace-nowrap">
            {t(lang, "rules")} {report.rules_date}
          </span>
        )}
      </Footer>
    </div>
  );
}
