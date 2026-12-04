// Screens about Livecanary itself: its crash records and its self-check.

import { useEffect, useState } from "react";
import type { View } from "../App";
import { exportRecords, getCrashes, markCrashesSeen } from "../backend";
import { crashStage, dayAndClock, partName, selfLead, t } from "../i18n";
import type { CrashList, Lang, SelfCheck } from "../types";
import { Button, Heading, Page, Station } from "../ui";

function Quiet({ children }: { children: React.ReactNode }) {
  return <p className="m-0 text-sm leading-normal text-mute">{children}</p>;
}

export function CrashView({ lang, onBack }: { lang: Lang; onBack: () => void }) {
  const [list, setList] = useState<CrashList | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [exported, setExported] = useState<string | null>(null);

  useEffect(() => {
    getCrashes()
      .then((found) => {
        setList(found);
        // Opening this screen is looking at the records: the newest is not announced again.
        return markCrashesSeen();
      })
      .catch((e: unknown) => setError(String(e)));
  }, []);

  const doExport = () =>
    exportRecords()
      .then((name) => {
        setError(null);
        setExported(name);
      })
      .catch((e: unknown) => setError(String(e)));

  return (
    <Page
      back={t(lang, "back")}
      onBack={onBack}
      title={t(lang, "crashTitle")}
      lead={t(lang, "crashLead")}
      footer={
        <>
          <span>{t(lang, "neverSent")}</span>
          <span>{t(lang, "kept30")}</span>
        </>
      }
    >
      {list && list.records.length === 0 && <p className="m-0 border-t border-edge pt-3 text-sm text-mute">{t(lang, "noCrashes")}</p>}
      {list?.records.map((r, i) => (
        <div key={`${r.at}-${i}`} className="flex flex-col gap-1 border-t border-edge pt-3">
          <div className="text-[15px] leading-snug font-semibold">{crashStage[r.stage][lang]}</div>
          <div className="text-sm text-mute tabular-nums">
            {dayAndClock(r.at, lang)} / Livecanary {r.app_version}
          </div>
        </div>
      ))}
      {list && list.unreadable > 0 && (
        <Quiet>
          {list.unreadable} {t(lang, "unreadableRecords")}
        </Quiet>
      )}
      <Heading>{t(lang, "holds")}</Heading>
      <Quiet>{t(lang, "holds1")}</Quiet>
      <Quiet>{t(lang, "holds2")}</Quiet>
      <Quiet>{t(lang, "holds3")}</Quiet>
      <div className="flex grow flex-col gap-3">
        <div>
          <Button onClick={() => void doExport()}>{t(lang, "exportFile")}</Button>
        </div>
        {exported && (
          <p className="m-0 text-sm leading-normal break-all text-mute">
            {t(lang, "exported")} {exported}
          </p>
        )}
        {error && <p className="m-0 text-[13px] break-all text-mute">{error}</p>}
      </div>
    </Page>
  );
}

export function SelfCheckView({ lang, check, go, onBack }: { lang: Lang; check: SelfCheck; go: (v: View) => void; onBack: () => void }) {
  return (
    <Page
      back={t(lang, "back")}
      onBack={onBack}
      title={t(lang, "selfTitle")}
      lead={selfLead(lang, check.checked_at)}
      footer={<span>{t(lang, "neverSent")}</span>}
    >
      <div className="grow pb-3">
        {check.parts.map((part, i) => (
          <Station
            key={part.id}
            status={part.status}
            lang={lang}
            title={partName[part.id][lang]}
            sub={part.detail[lang]}
            first={i === 0}
            last={i === check.parts.length - 1}
          >
            {part.action === "settings" && (
              <div>
                <Button onClick={() => go({ name: "settings", review: true })}>{t(lang, "reviewSettings")}</Button>
              </div>
            )}
          </Station>
        ))}
      </div>
    </Page>
  );
}
