// Mock-ups for the "Devices and drivers" stop: three ways to show which devices OBS uses. Not part
// of the app: opened only during development at /src/dev/devices/index.html?plan=a|b|c&lang=ja.
// Nothing here works. The devices are the made-up preview devices.

import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "../../index.css";
import { clock, headline, rowName, t } from "../../i18n";
import type { Device, Lang, Row } from "../../types";
import { Chip, Footer, Hero, Station, TextLink, TopBar } from "../../ui";
import { scenes } from "../preview";

const params = new URLSearchParams(window.location.search);
const plan = params.get("plan") ?? "a";
const none = params.get("none") === "1";
const lang: Lang = params.get("lang") === "ja" ? "ja" : "en";
document.documentElement.lang = lang;
const nothing = () => undefined;

const m = {
  noRuleYet: { en: "No rule covers these devices yet", ja: "この機材に当てはまるルールはまだありません" },
  named: { en: "Named in the OBS log", ja: "OBSのログに名前がある機材" },
  noDriver: { en: "driver version not read", ja: "ドライバーのバージョンは読めていません" },
  noneNamed: { en: "The OBS log names no devices yet", ja: "OBSのログに、まだ機材の名前がありません" },
  seeDevices: { en: "See the devices and drivers", ja: "機材とドライバーを見る" },
  countSub: { en: "No rule yet for the 2 devices in use by OBS", ja: "OBSで使用中の 2 台に当てはまるルールはまだありません" },
} as const;
const s = (w: Record<Lang, string>) => w[lang];

const report = scenes.clear;
const used: Device[] = none ? [] : report.devices.filter((d) => d.used_by_obs);
const driver = (d: Device) => (d.driver_version ? `${t(lang, "driver")} ${d.driver_version}` : s(m.noDriver));

/** Plan A: the devices, one line each, inside the stop. */
function PlanA() {
  return (
    <Station status="no_data" lang={lang} title={rowName.compat[lang]} sub={used.length > 0 ? s(m.noRuleYet) : s(m.noneNamed)} first>
      {used.length > 0 && (
        <div className="flex flex-col gap-2">
          <div className="text-[13px] text-mute">{s(m.named)}</div>
          {used.map((d) => (
            <div key={d.id} className="flex flex-col gap-0.5">
              <span className="text-[15px] leading-snug">{d.name}</span>
              <span className="text-[13px] leading-snug text-mute">{driver(d)}</span>
            </div>
          ))}
        </div>
      )}
    </Station>
  );
}

/** Plan B: the names as chips, and a link to the details with the drivers. */
function PlanB() {
  return (
    <Station status="no_data" lang={lang} title={rowName.compat[lang]} sub={used.length > 0 ? s(m.noRuleYet) : s(m.noneNamed)} first>
      {used.length > 0 && (
        <>
          <div className="flex flex-wrap gap-2">
            {used.map((d) => (
              <Chip key={d.id}>{d.name}</Chip>
            ))}
          </div>
          <TextLink onClick={nothing}>{s(m.seeDevices)}</TextLink>
        </>
      )}
    </Station>
  );
}

/** Plan C: the count as now, and a link to the details. */
function PlanC() {
  return (
    <Station status="no_data" lang={lang} title={rowName.compat[lang]} sub={used.length > 0 ? s(m.countSub) : s(m.noneNamed)} first>
      {used.length > 0 && <TextLink onClick={nothing}>{s(m.seeDevices)}</TextLink>}
    </Station>
  );
}

function Rest({ rows }: { rows: Row[] }) {
  return (
    <>
      {rows.map((row, i) => (
        <Station key={row.id} status={row.status} lang={lang} title={rowName[row.id][lang]} sub={row.summary[lang]} last={i === rows.length - 1} />
      ))}
    </>
  );
}

function Screen({ children }: { children: ReactNode }) {
  return (
    <div className="mx-auto flex min-h-[640px] w-[400px] flex-col bg-panel text-ink">
      <TopBar right={<div className="text-sm text-mute">{t(lang, "notLive")}</div>} />
      <main className="flex grow flex-col gap-[22px] px-5 pt-2 pb-4">
        <Hero sub={`${t(lang, "checkedAt")} ${clock(report.generated_at)}`}>{headline(lang, "clear", 0)}</Hero>
        <div>
          {children}
          <Rest rows={report.rows.slice(1)} />
        </div>
        <div className="mt-auto text-[13px] text-mute">
          {t(lang, "rules")} {report.rules_date}
        </div>
      </main>
      <Footer>
        <span>{report.obs_version ? `OBS Studio ${report.obs_version}` : ""}</span>
        <span>{t(lang, "notGuarantee")}</span>
      </Footer>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Screen>{plan === "b" ? <PlanB /> : plan === "c" ? <PlanC /> : <PlanA />}</Screen>
  </StrictMode>,
);
