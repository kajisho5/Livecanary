// The graphs of what this PC sends and how busy it is. The numbers come from the operating
// system through the Rust side (crates/core/src/load.rs). A number that was not known for a moment
// leaves a gap in the line; a number that could not be read at all is a dotted faint line and the
// word "Unknown", never a zero.

import { useEffect, useState } from "react";
import { getTimeline } from "../backend";
import { clock, t } from "../i18n";
import type { Lang, LoadPoint, LoadView, TimelineEvent } from "../types";
import { Page, TextLink } from "../ui";

type Key = "sending" | "receiving" | "cpu" | "gpu" | "memory";
type Metric = { key: Key; name: string; unit: "Mbps" | "%"; approximate: boolean; why: string | null };

const WINDOW_MS = 30 * 60_000;
const SPARK_MS = 10 * 60_000;
/** Two points further apart than this are not joined: nothing is known in between. */
const BREAK_MS = 30_000;

function metrics(lang: Lang, view: LoadView): Metric[] {
  return [
    { key: "sending", name: t(lang, "sending"), unit: "Mbps", approximate: false, why: view.missing.network },
    { key: "receiving", name: t(lang, "receiving"), unit: "Mbps", approximate: false, why: view.missing.network },
    { key: "cpu", name: "CPU", unit: "%", approximate: false, why: view.missing.cpu },
    { key: "gpu", name: "GPU", unit: "%", approximate: false, why: view.missing.gpu },
    { key: "memory", name: t(lang, "memory"), unit: "%", approximate: view.memory_approximate, why: view.missing.memory },
  ];
}

type Sample = { ms: number; value: number | null };

function samples(points: LoadPoint[], key: Key, from: number): Sample[] {
  return points.map((p) => ({ ms: Date.parse(p.at), value: p[key] })).filter((s) => Number.isFinite(s.ms) && s.ms >= from);
}

const known = (list: Sample[]) => list.flatMap((s) => (s.value === null ? [] : [s.value]));

/** The top of the scale: 100 for a percentage, a round number of megabits that fits the highest value. */
function scaleTop(unit: Metric["unit"], values: number[]): number {
  if (unit === "%") return 100;
  const highest = Math.max(0, ...values);
  for (let ten = 1; ; ten *= 10) {
    for (const step of [1, 2, 5]) if (step * ten >= highest) return step * ten;
  }
}

function format(m: Metric, value: number, lang: Lang): string {
  if (m.unit === "Mbps") return `${value.toFixed(value < 10 ? 1 : 0)} Mbps`;
  const text = `${Math.round(value)}%`;
  if (!m.approximate) return text;
  return lang === "ja" ? `約${text}` : `~${text}`;
}

/** The line as an SVG path. A missing value or a long gap starts a new piece. */
function linePath(list: Sample[], from: number, to: number, top: number, width: number, height: number): string {
  let d = "";
  let previous: Sample | null = null;
  for (const s of list) {
    if (s.value === null) {
      previous = null;
      continue;
    }
    const x = ((s.ms - from) / (to - from)) * width;
    const y = height - (Math.min(s.value, top) / top) * height;
    const join = previous !== null && s.ms - previous.ms <= BREAK_MS;
    d += `${join ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`;
    previous = s;
  }
  return d;
}

function Line({ list, from, to, top, width, height }: { list: Sample[]; from: number; to: number; top: number; width: number; height: number }) {
  if (known(list).length === 0) {
    return <path d={`M0 ${height / 2}H${width}`} className="stroke-faint" strokeWidth={2} strokeDasharray="2 5" strokeLinecap="round" />;
  }
  return <path d={linePath(list, from, to, top, width, height)} fill="none" className="stroke-ink" strokeWidth={1.5} strokeLinejoin="round" vectorEffect="non-scaling-stroke" />;
}

const lastOf = (points: LoadPoint[]) => points[points.length - 1];
const endOf = (points: LoadPoint[]) => Date.parse(lastOf(points).at);

function now(m: Metric, points: LoadPoint[], lang: Lang): string {
  const value = lastOf(points)[m.key];
  return value === null ? t(lang, "unknownValue") : format(m, value, lang);
}

/** Small lines for the last 10 minutes, on the "Early signs" stop of the checklist. */
export function LoadLines({ lang, view, onOpen }: { lang: Lang; view: LoadView; onOpen: () => void }) {
  if (view.points.length === 0) return <p className="m-0 text-sm leading-normal text-mute">{t(lang, "loadStarting")}</p>;
  const to = endOf(view.points);
  const from = to - SPARK_MS;
  return (
    <>
      <div className="grid grid-cols-[64px_minmax(0,1fr)_84px] items-center gap-x-3 gap-y-2">
        {metrics(lang, view).map((m) => {
          const list = samples(view.points, m.key, from);
          const unknown = lastOf(view.points)[m.key] === null;
          return (
            <div key={m.key} className="contents">
              <span className="text-[13px] text-mute">{m.name}</span>
              <svg width="100%" height={18} viewBox="0 0 200 18" preserveAspectRatio="none" aria-hidden="true" className="block overflow-visible">
                <Line list={list} from={from} to={to} top={scaleTop(m.unit, known(list))} width={200} height={18} />
              </svg>
              <span className={`text-right text-[13px] tabular-nums ${unknown ? "text-mute" : ""}`}>{now(m, view.points, lang)}</span>
            </div>
          );
        })}
      </div>
      <div className="text-[12px] text-mute">{t(lang, "last10")}</div>
      <div>
        <TextLink onClick={onOpen}>{t(lang, "see30")}</TextLink>
      </div>
    </>
  );
}

const hm = (ms: number) => {
  const d = new Date(ms);
  return `${d.getHours()}:${String(d.getMinutes()).padStart(2, "0")}`;
};

/** Time along the bottom of the graphs: the start, the middle and the end of the 30 minutes. */
function TimeAxis({ from, to }: { from: number; to: number }) {
  const marks: [number, string][] = [
    [from, "none"],
    [(from + to) / 2, "translateX(-50%)"],
    [to, "translateX(-100%)"],
  ];
  return (
    <div className="relative h-5 text-[12px] text-mute tabular-nums">
      {marks.map(([ms, shift]) => (
        <span key={ms} className="absolute top-1" style={{ left: `${((ms - from) / (to - from)) * 100}%`, transform: shift }}>
          {hm(ms)}
        </span>
      ))}
    </div>
  );
}

function Graph({ m, lang, view, from, to, marks }: { m: Metric; lang: Lang; view: LoadView; from: number; to: number; marks: number[] }) {
  const height = 56;
  const list = samples(view.points, m.key, from);
  const values = known(list);
  const top = scaleTop(m.unit, values);
  const unknown = lastOf(view.points)[m.key] === null;
  const unit = m.unit === "%" ? "%" : ` ${m.unit}`;
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-baseline justify-between gap-3">
        <span className="text-[15px] font-semibold">
          {m.name}
          {m.approximate && <span className="font-normal text-mute">{lang === "ja" ? `（${t(lang, "approximate")}）` : ` (${t(lang, "approximate")})`}</span>}
        </span>
        <span className={`text-[15px] tabular-nums ${unknown ? "text-mute" : ""}`}>{now(m, view.points, lang)}</span>
      </div>
      <div className="relative border-b border-edge" style={{ height }}>
        <svg width="100%" height={height} viewBox={`0 0 360 ${height}`} preserveAspectRatio="none" aria-hidden="true" className="block overflow-visible">
          <Line list={list} from={from} to={to} top={top} width={360} height={height} />
        </svg>
        {values.length > 0 &&
          marks.map((ms) => (
            <div key={ms} aria-hidden="true" className="absolute top-0 bottom-0 border-l border-dashed border-mute" style={{ left: `${((ms - from) / (to - from)) * 100}%` }} />
          ))}
      </div>
      <div className="flex justify-between gap-3 text-[12px] text-mute tabular-nums">
        <span>{values.length > 0 ? `${t(lang, "highest")} ${format(m, Math.max(...values), lang)}` : t(lang, "numberNotRead")}</span>
        <span className="whitespace-nowrap">
          {t(lang, "scale")} {lang === "ja" ? `0〜${top}${unit}` : `0–${top}${unit}`}
        </span>
      </div>
      {unknown && m.why && <p className="m-0 text-[12px] leading-normal break-all text-mute">{m.why}</p>}
    </div>
  );
}

/** The page with one graph per number for the last 30 minutes. */
export function LoadPage({ lang, view, onBack }: { lang: Lang; view: LoadView | null; onBack: () => void }) {
  const [events, setEvents] = useState<TimelineEvent[]>([]);
  useEffect(() => {
    getTimeline().then(setEvents, () => undefined);
  }, []);

  const footer = (
    <>
      <span>{t(lang, "neverSent")}</span>
      <span>{t(lang, "kept30min")}</span>
    </>
  );
  if (!view || view.points.length === 0) {
    return (
      <Page back={t(lang, "back")} onBack={onBack} title={t(lang, "loadTitle")} lead={t(lang, "loadLead")} footer={footer}>
        <p className="m-0 text-sm leading-normal text-mute">{t(lang, "loadStarting")}</p>
      </Page>
    );
  }

  const to = endOf(view.points);
  const from = to - WINDOW_MS;
  // Things in the record that asked for a look, as thin lines across the graphs.
  const shown = events.filter((e) => e.level !== "info").filter((e) => {
    const ms = Date.parse(e.at);
    return ms >= from && ms <= to;
  });
  return (
    <Page back={t(lang, "back")} onBack={onBack} title={t(lang, "loadTitle")} lead={t(lang, "loadLead")} footer={footer}>
      {shown.length > 0 && (
        <div className="flex flex-col gap-1">
          {shown.map((e, i) => (
            <div key={`${e.at}-${i}`} className="flex items-center gap-2 text-[13px] text-mute">
              <span className="inline-block h-3 border-l border-dashed border-mute" aria-hidden="true" />
              <span>
                {clock(e.at)} {e.text[lang]}
              </span>
            </div>
          ))}
        </div>
      )}
      {metrics(lang, view).map((m) => (
        <Graph key={m.key} m={m} lang={lang} view={view} from={from} to={to} marks={shown.map((e) => Date.parse(e.at))} />
      ))}
      <TimeAxis from={from} to={to} />
      <p className="m-0 text-sm leading-normal text-mute">{t(lang, "sendingNote")}</p>
      {view.memory_approximate && <p className="m-0 text-sm leading-normal text-mute">{t(lang, "memoryNote")}</p>}
    </Page>
  );
}
