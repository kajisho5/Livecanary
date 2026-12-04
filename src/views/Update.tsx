// New versions. Livecanary asks GitHub once a day (after the user allowed it) and only tells:
// it opens the release page and the user installs the new version by hand. Nothing is downloaded.
// See chapter 22 of docs/design.ja.md and crates/core/src/release.rs.

import type { ReactNode } from "react";
import { openRelease } from "../backend";
import { clock, dayAndClock, t } from "../i18n";
import type { Lang, Outcome, Release, Settings, UpdateView } from "../types";
import { Button, Chip, Heading, Page, TextLink } from "../ui";

const newerTitle = (lang: Lang, version: string) => (lang === "ja" ? `バージョン ${version} があります` : `Version ${version} is out`);
const youHave = (lang: Lang, version: string) => (lang === "ja" ? `いまは ${version} です` : `You have ${version}`);

/** When GitHub was last asked: "today at 11:02", or the date and time. */
function when(lang: Lang, at: string): string {
  const today = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  const day = `${today.getFullYear()}-${pad(today.getMonth() + 1)}-${pad(today.getDate())}`;
  if (at.startsWith(day)) return lang === "ja" ? `今日の ${clock(at)}` : `today at ${clock(at)}`;
  return dayAndClock(at, lang);
}

/** The line under "Look for new versions" in Settings: what the last question found. */
export function lastLooked(lang: Lang, view: UpdateView): string {
  const ja = lang === "ja";
  const now = ja ? `いまは ${view.current} です。` : `You have ${view.current}. `;
  if (!view.last_at || view.outcome.kind === "not_yet") return now + (ja ? "まだ一度も確認していません。" : "Nothing has been asked yet.");
  const at = when(lang, view.last_at);
  switch (view.outcome.kind) {
    case "up_to_date":
      return now + (ja ? `最後の確認は${at}で、新しいバージョンはありませんでした。` : `Last looked ${at}. Nothing newer.`);
    case "newer":
      return now + (ja ? `最後の確認は${at}で、バージョン ${view.outcome.release.version} が出ていました。` : `Last looked ${at}: version ${view.outcome.release.version} is out.`);
    case "none_published":
      return now + (ja ? `最後の確認は${at}で、公開されたバージョンはまだありませんでした。` : `Last looked ${at}. No version has been published yet.`);
    case "failed":
      return now + (ja ? `最後の確認は${at}でしたが、確認できませんでした。` : `Last looked ${at}, but the answer could not be read.`);
  }
}

/** One quiet line above the checklist. No colour: a new version is not a problem. */
function NoticeLine({ title, sub, children }: { title: string; sub: string; children: ReactNode }) {
  return (
    <div className="mx-5 flex flex-col gap-2.5 border-y border-edge py-3.5">
      <div className="flex flex-col gap-0.5">
        <div className="text-[15px] leading-snug font-semibold">{title}</div>
        <div className="text-sm leading-normal text-mute">{sub}</div>
      </div>
      <div className="flex flex-wrap gap-2">{children}</div>
    </div>
  );
}

/** Whether the checklist has a line about new versions. */
export function showsNotice(view: UpdateView | null): boolean {
  if (!view || view.quiet) return false;
  return view.consent === "not_asked" || (view.consent === "allowed" && view.outcome.kind === "newer");
}

/**
 * What the checklist shows about new versions: the first question (allow or turn off), or a newer
 * version. Nothing while a stream is live or being recorded, or while that is not known.
 */
export function UpdateNotice({
  lang,
  view,
  settings,
  onChange,
  onOpen,
}: {
  lang: Lang;
  view: UpdateView | null;
  settings: Settings;
  onChange: (next: Settings) => void;
  onOpen: () => void;
}) {
  if (!view || !showsNotice(view)) return null;
  if (view.consent === "not_asked") {
    return (
      <NoticeLine title={t(lang, "firstTitle")} sub={t(lang, "firstSub")}>
        <Button variant="outline" onClick={() => onChange({ ...settings, updates: "allowed" })}>
          {t(lang, "allow")}
        </Button>
        <Button variant="outline" onClick={() => onChange({ ...settings, updates: "off" })}>
          {t(lang, "turnOff")}
        </Button>
      </NoticeLine>
    );
  }
  if (view.outcome.kind === "newer") {
    return (
      <NoticeLine title={newerTitle(lang, view.outcome.release.version)} sub={youHave(lang, view.current)}>
        <Button variant="outline" onClick={onOpen}>
          {t(lang, "seeUpdate")}
        </Button>
      </NoticeLine>
    );
  }
  return null;
}

function Steps({ lang, view, release }: { lang: Lang; view: UpdateView; release: Release }) {
  const steps = [t(lang, "step1"), t(lang, "step2"), t(lang, view.os === "macos" ? "step3Mac" : "step3Windows")];
  return (
    <ol className="m-0 flex list-none flex-col gap-4 p-0">
      {steps.map((step, i) => (
        <li key={step} className="flex gap-3">
          <span className="flex size-[26px] shrink-0 items-center justify-center rounded-full text-sm font-semibold tabular-nums shadow-[inset_0_0_0_1.5px_var(--color-ink)]">
            {i + 1}
          </span>
          <span className="flex min-w-0 flex-col items-start gap-2 pt-0.5 text-[15px] leading-normal">
            {step}
            {i === 0 && release.file && <Chip>{release.file}</Chip>}
          </span>
        </li>
      ))}
    </ol>
  );
}

/** The page behind "See update": how to install the new version by hand, and the release page. */
export function UpdatePage({ lang, view, onBack }: { lang: Lang; view: UpdateView | null; onBack: () => void }) {
  const outcome: Outcome | undefined = view?.outcome;
  const footer = (
    <>
      <span>{t(lang, "nothingSent")}</span>
      <span>{t(lang, "noDownload")}</span>
    </>
  );
  if (!view || outcome?.kind !== "newer") {
    // The new version was installed meanwhile, or the answer changed: there is nothing to show.
    return (
      <Page back={t(lang, "back")} onBack={onBack} title={t(lang, "updates")} footer={footer}>
        <p className="m-0 grow text-sm leading-normal text-mute">{view ? lastLooked(lang, view) : t(lang, "loading")}</p>
      </Page>
    );
  }
  const { release, major } = outcome;
  const title = lang === "ja" ? `バージョン ${release.version} が出ています` : `Version ${release.version} is out`;
  const lead = lang === "ja" ? `いまは ${view.current} です。公開日は ${release.published} です。` : `You have ${view.current}. Released on ${release.published}.`;
  return (
    <Page back={t(lang, "back")} onBack={onBack} title={title} lead={lead} footer={footer}>
      {major && <p className="m-0 text-[15px] leading-normal">{t(lang, "majorNote")}</p>}
      <Heading>{t(lang, "howToInstall")}</Heading>
      <Steps lang={lang} view={view} release={release} />
      <div className="flex grow flex-col gap-3 pt-1">
        <div>
          <Button onClick={() => void openRelease(release.page)}>{t(lang, "openRelease")}</Button>
        </div>
        <p className="m-0 text-sm leading-normal text-mute">{t(lang, "releaseNotes")}</p>
      </div>
    </Page>
  );
}

/** The "Updates" part of Settings. */
export function UpdateSettings({
  lang,
  view,
  settings,
  onChange,
  onLookNow,
  onOpen,
  choice,
}: {
  lang: Lang;
  view: UpdateView | null;
  settings: Settings;
  onChange: (next: Settings) => void;
  onLookNow: () => void;
  onOpen: () => void;
  /** The checkbox, drawn as the other settings are. */
  choice: (checked: boolean, onToggle: (checked: boolean) => void) => ReactNode;
}) {
  const allowed = settings.updates === "allowed";
  const wait = view?.wait;
  const waitText = wait === "on_air" ? t(lang, "waitOnAir") : wait === "on_air_not_known" ? t(lang, "waitOnAirNotKnown") : wait === "settings_from_copy" ? t(lang, "waitSettingsCopy") : wait === "obs_open" ? t(lang, "waitObsOpen") : null;
  return (
    <>
      <Heading>{t(lang, "updates")}</Heading>
      {choice(allowed, (checked) => onChange({ ...settings, updates: checked ? "allowed" : "off" }))}
      {allowed && view && (
        <>
          <p className="m-0 text-sm leading-normal text-mute">{view.looking ? t(lang, "looking") : lastLooked(lang, view)}</p>
          {!view.looking && view.outcome.kind === "failed" && <p className="m-0 text-[12px] leading-normal break-all text-mute">{view.outcome.why}</p>}
          {!view.looking && view.outcome.kind === "newer" && <TextLink onClick={onOpen}>{t(lang, "seeUpdate")}</TextLink>}
          {waitText ? (
            <p className="m-0 text-sm leading-normal text-mute">{waitText}</p>
          ) : (
            <div>
              <Button variant="outline" onClick={onLookNow}>
                {t(lang, "checkNow")}
              </Button>
            </div>
          )}
        </>
      )}
    </>
  );
}
