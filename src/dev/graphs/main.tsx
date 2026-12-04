// Design mock-ups for issue #2: graphs of what this PC is sending and how busy it is. Not part of
// the app: this page is opened only during development, at
// /src/dev/graphs/index.html?plan=a|b|c&screen=list|detail&lang=ja, and nothing here is imported by
// the app. Nothing on these screens works; they show the look and the wording only. Every number,
// time and device name is made up.
//
// Three plans, each with two screens:
//   a  Beside the line: small lines on the "Early signs" stop, a page with one graph per number
//   b  In the record: one short line on the checklist, the graphs on top of the record
//   c  Time runs down: the upload line on the checklist, a page where time runs down like the line

import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "../../index.css";
import { clock, headline, rowName, t } from "../../i18n";
import type { Lang, Report } from "../../types";
import { Chip, Footer, Hero, Page, Station, TextLink, TopBar } from "../../ui";
import { report as previewReport } from "../preview";

const params = new URLSearchParams(window.location.search);
const plan = params.get("plan") ?? "a";
const screen = params.get("screen") ?? "list";
const lang: Lang = params.get("lang") === "ja" ? "ja" : "en";
document.documentElement.lang = lang;
const nothing = () => undefined;
const w = (en: string, ja: string) => (lang === "ja" ? ja : en);

// ---- Made-up numbers: 30 minutes, one reading every 5 seconds, from 11:30 to 12:00 ----

const POINTS = 361;
// Written as minutes after midnight, so the mock-up shows the same times in any time zone.
const START_MINUTE = 11 * 60 + 30;
const hm = (i: number) => {
  const minute = START_MINUTE + Math.floor((i * 5) / 60);
  return `${Math.floor(minute / 60)}:${String(minute % 60).padStart(2, "0")}`;
};

function random(seed: number) {
  let s = seed;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let x = Math.imul(s ^ (s >>> 15), 1 | s);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

function series(seed: number, base: number, wobble: number, shape?: (i: number) => number): number[] {
  const r = random(seed);
  let drift = 0;
  return Array.from({ length: POINTS }, (_, i) => {
    drift = drift * 0.9 + (r() - 0.5) * wobble;
    return Math.max(0, base + drift + (shape ? shape(i) : 0));
  });
}

// The upload dips for about 40 seconds at 11:54, when the capture device dropped out.
const DIP = 288;
const upload = series(1, 6.2, 0.5, (i) => (i >= DIP && i < DIP + 8 ? -4.1 : 0));
const download = series(2, 0.6, 0.4);
const cpu = series(3, 42, 9, (i) => (i >= DIP - 2 && i < DIP + 10 ? 14 : 0));
const gpu = params.get("gpu") === "unknown" ? null : series(4, 51, 8);
const memory = series(5, 58, 0.6, (i) => (i * 5) / POINTS);

type Metric = { key: string; name: string; values: number[] | null; max: number; unit: string; digits: number };

const metrics: Metric[] = [
  { key: "up", name: w("Sending", "上り"), values: upload, max: 10, unit: "Mbps", digits: 1 },
  { key: "down", name: w("Receiving", "下り"), values: download, max: 10, unit: "Mbps", digits: 1 },
  { key: "cpu", name: "CPU", values: cpu, max: 100, unit: "%", digits: 0 },
  { key: "gpu", name: "GPU", values: gpu, max: 100, unit: "%", digits: 0 },
  { key: "mem", name: w("Memory", "メモリ"), values: memory, max: 100, unit: "%", digits: 0 },
];

const fmt = (m: Metric, v: number) => `${v.toFixed(m.digits)}${m.unit === "%" ? "%" : ` ${m.unit}`}`;
const now = (m: Metric) => (m.values ? fmt(m, m.values[POINTS - 1]) : w("Unknown", "分かりません"));
const peak = (m: Metric) => (m.values ? fmt(m, Math.max(...m.values)) : "—");

const dropped = { i: DIP, text: w("Delta Capture 4K dropped out", "Delta Capture 4K が切れました") };

// ---- Parts ----

/** A plain line of values. The line is the only thing drawn; there is no fill and no colour. */
function Line({ values, max, width, height, stroke = 1.5, from = 0 }: { values: number[]; max: number; width: number; height: number; stroke?: number; from?: number }) {
  const shown = values.slice(from);
  const step = width / (shown.length - 1);
  const d = shown.map((v, i) => `${i === 0 ? "M" : "L"}${(i * step).toFixed(1)} ${(height - (Math.min(v, max) / max) * height).toFixed(1)}`).join("");
  return <path d={d} fill="none" className="stroke-ink" strokeWidth={stroke} strokeLinejoin="round" vectorEffect="non-scaling-stroke" />;
}

/** A value that could not be read: a dotted faint line, the same as a stop that has not started. */
function NoLine({ width, height }: { width: number; height: number }) {
  return <path d={`M0 ${height / 2}H${width}`} className="stroke-faint" strokeWidth={2} strokeDasharray="2 5" strokeLinecap="round" />;
}

function Spark({ m, width, height, from = POINTS - 120 }: { m: Metric; width: number; height: number; from?: number }) {
  return (
    <svg width="100%" height={height} viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" aria-hidden="true" className="block overflow-visible">
      {m.values ? <Line values={m.values} max={m.max} width={width} height={height} from={from} /> : <NoLine width={width} height={height} />}
    </svg>
  );
}

/** Time along the bottom of a graph, left to right. */
function TimeAxis() {
  const marks = [0, 180, 360];
  return (
    <div className="relative h-5 text-[12px] text-mute tabular-nums">
      {marks.map((i) => (
        <span key={i} className="absolute top-1" style={{ left: `${(i / (POINTS - 1)) * 100}%`, transform: i === 0 ? "none" : i === 360 ? "translateX(-100%)" : "translateX(-50%)" }}>
          {hm(i)}
        </span>
      ))}
    </div>
  );
}

/** The time of something in the record, as a thin vertical line across a graph. */
function Mark({ i }: { i: number }) {
  return <div aria-hidden="true" className="absolute top-0 bottom-0 border-l border-dashed border-mute" style={{ left: `${(i / (POINTS - 1)) * 100}%` }} />;
}

/** One graph: the name and the value now on top, the line under it, the highest value on the right. */
function Graph({ m, height = 56, marks = true }: { m: Metric; height?: number; marks?: boolean }) {
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-baseline justify-between gap-3">
        <span className="text-[15px] font-semibold">{m.name}</span>
        <span className={`text-[15px] tabular-nums ${m.values ? "" : "text-mute"}`}>{now(m)}</span>
      </div>
      <div className="relative border-b border-edge" style={{ height }}>
        <svg width="100%" height={height} viewBox={`0 0 360 ${height}`} preserveAspectRatio="none" aria-hidden="true" className="block overflow-visible">
          {m.values ? <Line values={m.values} max={m.max} width={360} height={height} /> : <NoLine width={360} height={height} />}
        </svg>
        {marks && m.values && <Mark i={dropped.i} />}
      </div>
      <div className="flex justify-between text-[12px] text-mute tabular-nums">
        <span>{m.values ? w(`Highest ${peak(m)}`, `いちばん高いとき ${peak(m)}`) : w("This number could not be read", "この数字は読めませんでした")}</span>
        <span>{w(`Scale 0–${m.max}${m.unit === "%" ? "%" : ` ${m.unit}`}`, `目盛り 0〜${m.max}${m.unit === "%" ? "%" : ` ${m.unit}`}`)}</span>
      </div>
    </div>
  );
}

// ---- The checklist with every row clear, so that only the new parts stand out ----

const clearReport = (): Report => {
  const r = previewReport();
  return { ...r, state: "clear", live: false, rows: r.rows.map((row) => (row.status === "check" ? { ...row, status: "clear", findings: [], changes: [] } : row)) };
};

function Checklist({ signs }: { signs: ReactNode }) {
  const report = clearReport();
  return (
    <div className="flex min-h-full flex-col">
      <TopBar right={<div className="text-sm whitespace-nowrap text-mute">{t(lang, "notLive")}</div>} />
      <main className="flex grow flex-col gap-[22px] px-5 pt-2 pb-4">
        <Hero sub={`${t(lang, "checkedAt")} ${clock(report.generated_at)}`}>{headline(lang, "clear", 0)}</Hero>
        <div>
          {report.rows.map((row, index) => (
            <Station
              key={row.id}
              status={row.status}
              lang={lang}
              title={rowName[row.id][lang]}
              sub={row.id === "signs" ? w("No audio lag in the OBS log", "OBSのログに音声の遅れはありません") : row.summary[lang]}
              first={index === 0}
              last={index === report.rows.length - 1}
            >
              {row.id === "signs" && signs}
            </Station>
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
        <span className="whitespace-nowrap">OBS Studio 33.0.1</span>
        <span>{t(lang, "notGuarantee")}</span>
      </Footer>
    </div>
  );
}

const sendingNote = w(
  "Sending and receiving are what the whole PC moves now, not what your line can carry.",
  "上りと下りは、このPC全体でいま送っている量と受け取っている量です。回線の上限ではありません。",
);

// ---- Plan A: beside the line ----

function PlanAList() {
  return (
    <Checklist
      signs={
        <>
          <div className="grid grid-cols-[64px_minmax(0,1fr)_84px] items-center gap-x-3 gap-y-2">
            {metrics.map((m) => (
              <div key={m.key} className="contents">
                <span className="text-[13px] text-mute">{m.name}</span>
                <Spark m={m} width={200} height={18} />
                <span className="text-right text-[13px] tabular-nums">{now(m)}</span>
              </div>
            ))}
          </div>
          <div className="text-[12px] text-mute">{w("The last 10 minutes", "直近10分")}</div>
          <div>
            <TextLink onClick={nothing}>{w("See 30 minutes", "30分のグラフを見る")}</TextLink>
          </div>
        </>
      }
    />
  );
}

function PlanADetail() {
  return (
    <Page
      back={t(lang, "back")}
      onBack={nothing}
      title={w("What this PC is doing", "PCの様子")}
      lead={w("The last 30 minutes. Read from the OS every 5 seconds.", "直近30分。5秒ごとにOSの数字を読んでいます。")}
      footer={
        <>
          <span>{w("Not sent anywhere", "どこにも送りません")}</span>
          <span>{w("Kept for 30 minutes", "30分だけ残します")}</span>
        </>
      }
    >
      <div className="flex items-center gap-2 text-[13px] text-mute">
        <span className="inline-block h-3 border-l border-dashed border-mute" aria-hidden="true" />
        <span>
          {hm(dropped.i)} {dropped.text}
        </span>
      </div>
      {metrics.map((m) => (
        <Graph key={m.key} m={m} />
      ))}
      <TimeAxis />
      <p className="m-0 text-sm leading-normal text-mute">{sendingNote}</p>
    </Page>
  );
}

// ---- Plan B: in the record ----

function PlanBList() {
  return (
    <Checklist
      signs={
        <>
          <div className="text-sm leading-normal">
            {w(`Now sending ${now(metrics[0])}, CPU ${now(metrics[2])}`, `いま 上り ${now(metrics[0])}、CPU ${now(metrics[2])}`)}
          </div>
          <div>
            <TextLink onClick={nothing}>{w("See the graphs in the record", "記録でグラフを見る")}</TextLink>
          </div>
        </>
      }
    />
  );
}

/** A lane: the name on the left, the line in the middle, the value now on the right. */
function Lane({ m }: { m: Metric }) {
  return (
    <div className="grid grid-cols-[60px_minmax(0,1fr)_76px] items-center gap-x-3">
      <span className="text-[13px] text-mute">{m.name}</span>
      <div className="relative h-8 border-b border-edge">
        <Spark m={m} width={240} height={32} from={0} />
        <Mark i={dropped.i} />
      </div>
      <span className="text-right text-[13px] tabular-nums">{now(m)}</span>
    </div>
  );
}

function PlanBDetail() {
  const events = [
    { at: hm(dropped.i), text: dropped.text, chip: true },
    { at: "11:38", text: w("The stream started", "配信を始めました"), chip: false },
    { at: "11:32", text: w("OBS started", "OBSが起動しました"), chip: false },
  ];
  return (
    <Page
      back={t(lang, "back")}
      onBack={nothing}
      title={t(lang, "timelineTitle")}
      footer={<span>{t(lang, "keptLocal")}</span>}
    >
      <div className="flex flex-col gap-2">
        {metrics.map((m) => (
          <Lane key={m.key} m={m} />
        ))}
        <div className="grid grid-cols-[60px_minmax(0,1fr)_76px] gap-x-3">
          <span />
          <TimeAxis />
          <span />
        </div>
        <p className="m-0 text-[13px] leading-normal text-mute">{sendingNote}</p>
      </div>
      {events.map((e) => (
        <div key={e.at} className="flex items-start gap-3 border-t border-edge pt-3">
          <div className="w-11 shrink-0 pt-px text-sm text-mute tabular-nums">{e.at}</div>
          <div className="flex min-w-0 grow flex-col items-start gap-1.5 text-[15px] leading-snug">
            <span className={e.chip ? "font-semibold" : ""}>{e.text}</span>
            {e.chip && <Chip tone="amber">{w("Look at this", "見てほしい")}</Chip>}
          </div>
        </div>
      ))}
    </Page>
  );
}

// ---- Plan C: time runs down ----

function PlanCList() {
  const up = metrics[0];
  return (
    <Checklist
      signs={
        <>
          <div className="flex items-baseline justify-between gap-3">
            <span className="text-sm">{w("Sending", "上り")}</span>
            <span className="text-sm tabular-nums">{now(up)}</span>
          </div>
          <div className="border-b border-edge">
            <Spark m={up} width={300} height={36} from={0} />
          </div>
          <div>
            <TextLink onClick={nothing}>{w("See sending, CPU, GPU and memory", "上り、CPU、GPU、メモリを見る")}</TextLink>
          </div>
        </>
      }
    />
  );
}

/** A column whose line runs down the page: newest at the top, like the record. */
function Column({ m, height }: { m: Metric; height: number }) {
  const width = 60;
  const shown = m.values ? [...m.values].reverse() : null;
  const step = height / (POINTS - 1);
  const d = shown?.map((v, i) => `${i === 0 ? "M" : "L"}${((Math.min(v, m.max) / m.max) * width).toFixed(1)} ${(i * step).toFixed(1)}`).join("");
  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      <div className="flex flex-col">
        <span className="text-[13px] text-mute">{m.name}</span>
        <span className="text-[15px] tabular-nums">{now(m)}</span>
      </div>
      <svg width="100%" height={height} viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none" aria-hidden="true" className="block border-l border-edge">
        {d ? <path d={d} fill="none" className="stroke-ink" strokeWidth={1.5} vectorEffect="non-scaling-stroke" /> : <path d={`M${width / 2} 0V${height}`} className="stroke-faint" strokeWidth={2} strokeDasharray="2 5" />}
      </svg>
    </div>
  );
}

function PlanCDetail() {
  const height = 420;
  const shown = [metrics[0], metrics[2], metrics[3], metrics[4]];
  const marks = [0, 120, 240, 360];
  const dropY = ((POINTS - 1 - dropped.i) / (POINTS - 1)) * height;
  return (
    <Page
      back={t(lang, "back")}
      onBack={nothing}
      title={w("What this PC is doing", "PCの様子")}
      lead={w("Newest at the top. Read from the OS every 5 seconds.", "上ほど新しい時刻です。5秒ごとに読んでいます。")}
      footer={
        <>
          <span>{w("Not sent anywhere", "どこにも送りません")}</span>
          <span>{w("Kept for 30 minutes", "30分だけ残します")}</span>
        </>
      }
    >
      <div className="grid grid-cols-[40px_repeat(4,minmax(0,1fr))] gap-x-3">
        <div className="relative" style={{ marginTop: 44, height }}>
          {marks.map((i) => (
            <span key={i} className="absolute left-0 text-[12px] text-mute tabular-nums" style={{ top: ((POINTS - 1 - i) / (POINTS - 1)) * height - 8 }}>
              {hm(i)}
            </span>
          ))}
        </div>
        {shown.map((m) => (
          <Column key={m.key} m={m} height={height} />
        ))}
      </div>
      <div className="relative -mt-[18px]" style={{ height: 0 }}>
        <div className="absolute right-0 left-[52px] border-t border-dashed border-mute" style={{ top: -height + dropY }} />
      </div>
      <div className="flex items-center gap-2 text-[13px] text-mute">
        <span className="inline-block w-4 border-t border-dashed border-mute" aria-hidden="true" />
        <span>
          {hm(dropped.i)} {dropped.text}
        </span>
      </div>
      <p className="m-0 text-sm leading-normal text-mute">{sendingNote}</p>
    </Page>
  );
}

const screens: Record<string, () => ReactNode> = {
  "a-list": PlanAList,
  "a-detail": PlanADetail,
  "b-list": PlanBList,
  "b-detail": PlanBDetail,
  "c-list": PlanCList,
  "c-detail": PlanCDetail,
};

const Screen = screens[`${plan}-${screen}`] ?? PlanAList;

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Screen />
  </StrictMode>,
);
