// Mirrors the data the Rust core sends. See crates/core/src/report.rs.

export type Lang = "en" | "ja";
export type Text = { en: string; ja: string };
export type Level = "info" | "warn" | "critical";
export type RowStatus = "clear" | "check" | "alert" | "no_data";
export type State = "clear" | "check" | "alert" | "waiting";
export type RowId = "compat" | "settings" | "signs" | "incidents" | "changes";

export type Finding = {
  rule_id: string;
  pillar: "compat" | "settings" | "signs";
  level: Level;
  title: Text;
  message: Text;
  fix: Text[];
  open: string | null;
  /** Devices this finding is about. Empty for most rules. */
  names: string[];
  sources: string[];
  checked: string;
  stale: boolean;
};

export type Change = { key: string; level: Level; title: Text; was: string; now: string };

export type TimelineEvent = {
  at: string;
  kind: string;
  level: Level;
  text: Text;
  device?: string | null;
  clue?: Text | null;
};

export type Device = {
  id: string;
  name: string;
  class: string;
  driver_version: string | null;
  status: string | null;
  used_by_obs: boolean;
};

export type Row = {
  id: RowId;
  status: RowStatus;
  summary: Text;
  findings: Finding[];
  changes: Change[];
  events: TimelineEvent[];
};

export type Report = {
  state: State;
  generated_at: string;
  os: string;
  obs_running: boolean;
  /** False when the running programs could not be read. */
  obs_running_known: boolean;
  obs_version: string | null;
  live: boolean;
  /** False when whether a stream is live could not be read. */
  live_known: boolean;
  recording: boolean;
  rows: Row[];
  devices: Device[];
  unknown: { key: string; why: string }[];
  rules_date: string | null;
  baseline_at: string | null;
};

/** Livecanary's own parts, as checked when it started. See crates/core/src/selfcheck.rs. */
export type PartId = "fonts" | "rules" | "settings" | "baseline" | "timeline" | "data_folder" | "looking" | "window";
export type Part = { id: PartId; status: RowStatus; detail: Text; action?: string | null };
export type SelfCheck = { checked_at: string; parts: Part[] };

/** Something about Livecanary itself to look at. Shown first on the checklist. */
export type Notice = { kind: string; title: Text; text: Text; action: "crash" | "selfcheck" };

export type SelfReport = { check: SelfCheck; notices: Notice[]; crash_records: number };

export type CrashStage = "starting" | "reading" | "judging" | "saving" | "other";
export type CrashRecord = {
  format: number;
  at: string;
  app_version: string;
  os: string;
  stage: CrashStage;
  message: string;
  location?: string | null;
};
export type CrashList = { records: CrashRecord[]; unreadable: number };

export type Settings = {
  language: Lang;
  /** False until a language has been chosen; the window then picks the system's on first run. */
  language_chosen: boolean;
  show_alerts_while_live: boolean;
  quiet_while_obs_open: boolean;
  autostart: boolean;
  /** Whether Livecanary may ask GitHub once a day for a new version. Nothing is asked until "allowed". */
  updates: Consent;
};

/** New versions. See crates/core/src/release.rs and update.rs. */
export type Consent = "not_asked" | "allowed" | "off";
export type Os = "windows" | "macos" | "other";
export type Release = { version: string; published: string; page: string; file: string | null };
export type Outcome =
  | { kind: "not_yet" }
  | { kind: "up_to_date" }
  | { kind: "newer"; release: Release; major: boolean }
  | { kind: "none_published" }
  | { kind: "failed"; why: string };
export type WhyWait = "not_allowed" | "on_air" | "on_air_not_known" | "settings_from_copy" | "obs_open" | "too_soon";
export type UpdateView = {
  consent: Consent;
  current: string;
  os: Os;
  looking: boolean;
  /** When GitHub was last asked. */
  last_at: string | null;
  outcome: Outcome;
  /** Live, recording, or not known: nothing about updates appears on the checklist. */
  quiet: boolean;
  /** Why "Look now" cannot ask now. */
  wait: WhyWait | null;
};

/** One moment on the graphs. `null` means the number is not known for that moment. See crates/core/src/load.rs. */
export type LoadPoint = {
  at: string;
  /** Megabits per second. */
  sending: number | null;
  receiving: number | null;
  /** Percent. */
  cpu: number | null;
  gpu: number | null;
  memory: number | null;
};
export type LoadNotes = { network: string | null; cpu: string | null; gpu: string | null; memory: string | null };
export type LoadView = {
  every_seconds: number;
  points: LoadPoint[];
  /** Why the newest value of each number is missing, if it is. */
  missing: LoadNotes;
  /** True where Livecanary works the memory value out from parts the OS gives (macOS). */
  memory_approximate: boolean;
};
