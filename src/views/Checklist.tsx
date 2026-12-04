import type { ReactNode } from "react";
import type { View } from "../App";
import { openSource, openTarget } from "../backend";
import { clock, headline, moreDevices, rowName, t } from "../i18n";
import type { Device, Finding, Lang, LoadView, Notice, Report, Row } from "../types";
import { Button, Chip, Footer, Hero, Station, TextLink, TopBar } from "../ui";
import { LoadLines } from "./Load";

/** What a stop says. A stop with something to look at says what it is, not the name of the row. */
function titleOf(row: Row, lang: Lang): { title: string; sub?: string } {
  const loud = row.findings.find((f) => f.level !== "info");
  if (row.status === "clear" || row.status === "no_data") return { title: rowName[row.id][lang], sub: row.summary[lang] };
  return { title: loud ? loud.title[lang] : row.summary[lang] };
}

function Buttons({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap items-center gap-2">{children}</div>;
}

function Text({ children }: { children: ReactNode }) {
  return <p className="m-0 text-sm leading-normal text-mute">{children}</p>;
}

function FindingBody({ finding, lang, go, withTitle }: { finding: Finding; lang: Lang; go: (v: View) => void; withTitle: boolean }) {
  const target = finding.open;
  return (
    <>
      {withTitle && <div className="text-[17px] leading-snug font-semibold">{finding.title[lang]}</div>}
      <Text>{finding.message[lang]}</Text>
      {finding.names.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {finding.names.map((name) => (
            <Chip key={name}>{name}</Chip>
          ))}
        </div>
      )}
      <Buttons>
        {finding.fix.length > 0 && <Button onClick={() => go({ name: "fix", finding })}>{t(lang, "howToFix")}</Button>}
        {target && (
          <Button variant="outline" onClick={() => void openTarget(target)}>
            {t(lang, "openSettings")}
          </Button>
        )}
        {finding.fix.length === 0 && finding.sources[0] && <TextLink onClick={() => void openSource(finding.sources[0])}>{t(lang, "source")}</TextLink>}
      </Buttons>
    </>
  );
}

/** How many devices the stop lists before it points to the details screen for the rest. */
const SHOWN_DEVICES = 5;

/** The devices OBS uses (named in its log), with their driver versions: plan A of design chapter 26. */
function UsedDevices({ devices, lang, go }: { devices: Device[]; lang: Lang; go: (v: View) => void }) {
  if (devices.length === 0) return null;
  const rest = devices.length - SHOWN_DEVICES;
  return (
    <div className="flex flex-col gap-2">
      <div className="text-[13px] text-mute">{t(lang, "namedInLog")}</div>
      {devices.slice(0, SHOWN_DEVICES).map((d) => (
        <div key={d.id + d.name} className="flex flex-col gap-0.5">
          <span className="text-[15px] leading-snug break-words">{d.name}</span>
          <span className="text-[13px] leading-snug text-mute">{d.driver_version ? `${t(lang, "driver")} ${d.driver_version}` : t(lang, "driverNotRead")}</span>
        </div>
      ))}
      {rest > 0 && (
        <TextLink onClick={() => go({ name: "details" })}>
          {moreDevices(lang, rest)}
        </TextLink>
      )}
    </div>
  );
}

function RowBody({
  row,
  lang,
  load,
  go,
  onSaveBaseline,
  devices,
}: {
  row: Row;
  lang: Lang;
  load: LoadView | null;
  go: (v: View) => void;
  onSaveBaseline: () => void;
  devices: Device[];
}) {
  const loud = row.findings.filter((f) => f.level !== "info");
  const quiet = row.findings.filter((f) => f.level === "info");
  const last = row.events[row.events.length - 1];
  const tone = row.status === "alert" ? "red" : "amber";
  return (
    <>
      {loud.map((f, i) => (
        <FindingBody key={f.rule_id} finding={f} lang={lang} go={go} withTitle={i > 0} />
      ))}
      {row.id === "compat" && <UsedDevices devices={devices} lang={lang} go={go} />}
      {row.id === "incidents" && row.status !== "clear" && (
        <>
          {last?.device && (
            <div className="flex items-center gap-2">
              <Chip tone={tone}>{clock(last.at)}</Chip>
              <div aria-hidden="true" className={`grow border-t-2 border-dashed ${tone === "red" ? "border-red" : "border-amber"}`} />
              <Chip>{last.device}</Chip>
            </div>
          )}
          {last?.clue && <Text>{last.clue[lang]}</Text>}
          <Buttons>
            <Button onClick={() => go({ name: "timeline" })}>{t(lang, "seeTimeline")}</Button>
          </Buttons>
        </>
      )}
      {/* Audio lag is in the timeline; the signs that come from rules are not. */}
      {row.id === "signs" && row.status === "check" && loud.length === 0 && (
        <Buttons>
          <Button onClick={() => go({ name: "timeline" })}>{t(lang, "seeTimeline")}</Button>
        </Buttons>
      )}
      {row.id === "signs" && load && <LoadLines lang={lang} view={load} onOpen={() => go({ name: "load" })} />}
      {row.id === "changes" && row.changes.length > 0 && (
        <Buttons>
          <Button variant={row.status === "check" ? "solid" : "outline"} onClick={() => go({ name: "changes" })}>
            {t(lang, "seeChanges")}
          </Button>
        </Buttons>
      )}
      {row.id === "changes" && row.status === "no_data" && (
        <Buttons>
          <Button variant="outline" onClick={onSaveBaseline}>
            {t(lang, "saveBaseline")}
          </Button>
        </Buttons>
      )}
      {quiet.map((f) => (
        <TextLink key={f.rule_id} onClick={() => go({ name: "fix", finding: f })}>
          {f.title[lang]}
        </TextLink>
      ))}
    </>
  );
}

export function Checklist({
  lang,
  report,
  load,
  notices,
  update,
  go,
  onSaveBaseline,
}: {
  lang: Lang;
  report: Report;
  /** What the PC sends and how busy it is. Null until it could be fetched. */
  load: LoadView | null;
  /** Things about Livecanary itself. Each is one more stop, put first on the line. */
  notices: Notice[];
  /** The line about new versions above the checklist, if there is one. */
  update?: ReactNode;
  go: (v: View) => void;
  onSaveBaseline: () => void;
}) {
  const toCheck = report.rows.filter((r) => r.status === "check" || r.status === "alert").length + notices.length;
  const used = report.devices.filter((d) => d.used_by_obs);
  // What could not be read is said so, not shown as "not live" or "not running".
  const liveText = report.live
    ? t(lang, "live")
    : !report.obs_running_known || (report.obs_running && !report.live_known)
      ? t(lang, "liveNotKnown")
      : report.obs_running
        ? t(lang, "notLive")
        : t(lang, "obsNotRunning");
  // Livecanary's own trouble asks for a look, but it is never a problem with the stream.
  const state = notices.length > 0 && report.state !== "alert" ? "check" : report.state;
  const calm = state === "clear" || state === "waiting";

  return (
    <div className="flex min-h-full flex-col">
      <TopBar right={<div className={`text-sm whitespace-nowrap ${report.live ? "font-semibold text-red" : "text-mute"}`}>{liveText}</div>} />

      {update}
      <main className={`flex grow flex-col gap-[22px] px-5 pb-4 ${update ? "pt-5" : "pt-2"}`}>
        <Hero tone={state === "alert" ? "red" : "ink"} sub={calm ? `${t(lang, "checkedAt")} ${clock(report.generated_at)}` : undefined}>
          {headline(lang, state, toCheck)}
        </Hero>

        <div>
          {notices.map((notice, index) => (
            <Station key={`${notice.kind}-${index}`} status="check" lang={lang} title={notice.title[lang]} first={index === 0}>
              <Text>{notice.text[lang]}</Text>
              <Buttons>
                <Button onClick={() => go({ name: notice.action })}>{t(lang, notice.action === "crash" ? "seeRecord" : "seeSelfCheck")}</Button>
              </Buttons>
            </Station>
          ))}
          {report.rows.map((row, index) => {
            const { title, sub } = titleOf(row, lang);
            return (
              <Station key={row.id} status={row.status} lang={lang} title={title} sub={sub} first={index === 0 && notices.length === 0} last={index === report.rows.length - 1}>
                <RowBody row={row} lang={lang} load={load} go={go} onSaveBaseline={onSaveBaseline} devices={used} />
              </Station>
            );
          })}
        </div>

        <div className="mt-auto flex flex-col gap-1 text-[13px] leading-normal text-mute">
          {report.unknown.length > 0 && (
            <div>
              {report.unknown.length} {t(lang, "couldNotRead")}
            </div>
          )}
          {report.rules_date && (
            <div>
              {t(lang, "rules")} {report.rules_date}
            </div>
          )}
          <nav className="flex flex-wrap gap-x-5">
            <TextLink onClick={() => go({ name: "timeline" })}>{t(lang, "timeline")}</TextLink>
            <TextLink onClick={() => go({ name: "details" })}>{t(lang, "details")}</TextLink>
            <TextLink onClick={() => go({ name: "settings" })}>{t(lang, "settings")}</TextLink>
          </nav>
        </div>
      </main>

      <Footer>
        <span className="whitespace-nowrap">{report.obs_version ? `OBS Studio ${report.obs_version}` : ""}</span>
        <span>{t(lang, "notGuarantee")}</span>
      </Footer>
    </div>
  );
}
