// The only place that talks to the Rust side. In a plain browser during development there is no
// Rust side, so the design preview data from src/dev is used instead. That data never ships in
// the app: the import below is removed from production builds.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CrashList, LoadView, Report, SelfReport, Settings, TimelineEvent, UpdateView } from "./types";

type Preview = typeof import("./dev/preview");
let preview: Promise<Preview> | null = null;

function devPreview(): Promise<Preview> {
  if (!import.meta.env.DEV) {
    throw new Error("Livecanary's window must be opened by the Livecanary app.");
  }
  preview ??= import("./dev/preview");
  return preview;
}

async function call<T>(command: string, args: Record<string, unknown>, inPreview: (p: Preview) => T): Promise<T> {
  if (isTauri()) return invoke<T>(command, args);
  return inPreview(await devPreview());
}

// null until the first look is done; the report then arrives through onReport.
export const getReport = () => call<Report | null>("get_report", {}, (p) => p.report());
export const getLoad = () => call<LoadView>("get_load", {}, (p) => p.load());
export const getTimeline = () => call<TimelineEvent[]>("get_timeline", {}, (p) => p.timeline());
export const saveBaseline = () => call<Report>("save_baseline", {}, (p) => p.saveBaseline());
export const getSettings = () => call<Settings>("get_settings", {}, (p) => p.settings());
export const setSettings = (settings: Settings) => call<Settings>("set_settings", { settings }, (p) => p.setSettings(settings));
export const openTarget = (name: string) => call<void>("open_target", { name }, () => undefined);
export const openSource = (url: string) => call<void>("open_source", { url }, () => void window.open(url, "_blank", "noopener"));

export const getSelf = () => call<SelfReport>("get_self", {}, (p) => p.selfReport());
export const reportFonts = (loaded: number) => call<void>("report_fonts", { loaded }, () => undefined);
export const getCrashes = () => call<CrashList>("get_crashes", {}, (p) => p.crashes());
export const markCrashesSeen = () => call<void>("mark_crashes_seen", {}, () => undefined);
export const exportRecords = () => call<string>("export_records", {}, (p) => p.exportRecords());

export const getUpdate = () => call<UpdateView>("get_update", {}, (p) => p.update());
export const lookNow = () => call<UpdateView>("look_now", {}, (p) => p.update());
export const openRelease = (url: string) => call<void>("open_release", { url }, () => void window.open(url, "_blank", "noopener"));

/** Called when an answer from GitHub about a new version has arrived. */
export async function onUpdate(handler: () => void): Promise<() => void> {
  if (!isTauri()) return () => undefined;
  return listen("update", () => handler());
}

/** Called when a look stopped unexpectedly before any look had worked. */
export async function onLookFailed(handler: () => void): Promise<() => void> {
  if (!isTauri()) return () => undefined;
  return listen("look-failed", () => handler());
}

export async function onReport(handler: (report: Report) => void): Promise<() => void> {
  if (!isTauri()) return () => undefined;
  return listen<Report>("report", (event) => handler(event.payload));
}
