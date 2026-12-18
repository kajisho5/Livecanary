//! Livecanary checking itself: whether its own parts and files could be read when it started.
//! A part that failed does not stop the rest. It is shown as it is, never as "clear".

use crate::crash::CrashRecord;
use crate::report::{Report, RowStatus};
use crate::store::{Cause, FileState};
use crate::text::Text;
use chrono::{DateTime, Local, SecondsFormat};
use serde::{Deserialize, Serialize};

/// After this many looks in a row have failed, the user is told.
pub const LOOK_FAILURES_TO_TELL: u32 = 3;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PartId {
    Fonts,
    Rules,
    Settings,
    Baseline,
    Timeline,
    DataFolder,
    /// The loop that looks at the PC. Listed only while it is failing.
    Looking,
    /// The window. Listed only when making it failed.
    Window,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Part {
    pub id: PartId,
    pub status: RowStatus,
    pub detail: Text,
    /// A screen the window can offer to open for this part: "settings".
    #[serde(default)]
    pub action: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SelfCheck {
    /// Local time, RFC 3339.
    pub checked_at: String,
    pub parts: Vec<Part>,
}

/// Something about Livecanary itself that the user should see. Shown first on the checklist.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Notice {
    /// "crashed", "file", "fonts", "folder" or "looking".
    pub kind: String,
    pub title: Text,
    pub text: Text,
    /// The screen that tells more: "crash" or "selfcheck".
    pub action: String,
}

/// What the app found when it started, and since.
#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    /// Fonts the window could load, and how many are built in. `None` until the window has said.
    pub fonts: Option<(u32, u32)>,
    pub rules_loaded: usize,
    pub settings: FileState,
    pub baseline: FileState,
    pub timeline: FileState,
    /// The reason the last save of the timeline failed, if it did.
    pub timeline_not_saved: Option<String>,
    pub folder: Result<(), String>,
    /// How many looks in a row have failed.
    pub look_failures: u32,
    /// Making the window failed: how many times it has been tried, and the last reason.
    /// `None` once the window has been made.
    pub window_not_made: Option<(u32, String)>,
}

impl Inputs {
    pub fn healthy(rules_loaded: usize) -> Inputs {
        Inputs {
            fonts: Some((6, 6)),
            rules_loaded,
            settings: FileState::Ok,
            baseline: FileState::Ok,
            timeline: FileState::Ok,
            timeline_not_saved: None,
            folder: Ok(()),
            look_failures: 0,
            window_not_made: None,
        }
    }
}

/// A saved time as the window shows it: `12-03 21:40` and `12月3日 21:40`.
pub fn short_time(at: &str) -> Text {
    match DateTime::parse_from_rfc3339(at) {
        Ok(t) => Text::new(t.format("%m-%d %H:%M").to_string(), t.format("%-m月%-d日 %H:%M").to_string()),
        Err(_) => Text::new(at, at),
    }
}

struct FileWords {
    file: &'static str,
    /// What is used when neither the file nor a copy can be read.
    fallback: Text,
}

fn file_words(id: PartId) -> FileWords {
    match id {
        PartId::Settings => FileWords { file: "settings.json", fallback: Text::new("Livecanary is using the default settings.", "初期の設定で動いています。") },
        PartId::Baseline => FileWords { file: "baseline.json", fallback: Text::new("No baseline is in use.", "基準は使っていません。") },
        _ => FileWords { file: "timeline.json", fallback: Text::new("A new record was started.", "新しい記録を始めました。") },
    }
}

fn join(parts: &[Text]) -> Text {
    Text::new(parts.iter().map(|t| t.en.as_str()).collect::<Vec<_>>().join(" "), parts.iter().map(|t| t.ja.as_str()).collect::<Vec<_>>().concat())
}

/// What is in use instead of the file, in one sentence.
fn in_use(state: &FileState, words: &FileWords) -> Option<Text> {
    let copy = |saved: &Option<String>| match saved.as_deref().map(short_time) {
        Some(t) => Text::new(format!("Livecanary is using the copy saved on {}.", t.en), format!("{} に保存した控えを使っています。", t.ja)),
        None => Text::new("Livecanary is using the copy it kept.", "残してあった控えを使っています。"),
    };
    match state {
        FileState::Ok | FileState::Missing => None,
        FileState::UsedCopy { copy_saved_at, .. } => Some(copy(copy_saved_at)),
        FileState::Newer { used_copy: true, copy_saved_at, .. } => Some(copy(copy_saved_at)),
        FileState::Damaged { .. } | FileState::Newer { used_copy: false, .. } => Some(words.fallback.clone()),
    }
}

fn cause_of(state: &FileState) -> Option<&Cause> {
    match state {
        FileState::UsedCopy { cause, .. } | FileState::Damaged { cause, .. } => Some(cause),
        _ => None,
    }
}

/// What was wrong with the file, and where it is now. Each says only what happened: a file that
/// could not be opened is not called damaged, and a file is named where it really is.
fn what_happened(state: &FileState, file: &str) -> (Text, Text) {
    let copy_unread = matches!(state, FileState::Damaged { .. });
    match cause_of(state) {
        Some(Cause::Damaged { kept_as: Some(name) }) => (
            Text::new("Damaged.", "壊れていました。"),
            Text::new(format!("The damaged file is kept as {name}."), format!("壊れたファイルは {name} として残してあります。")),
        ),
        Some(Cause::Damaged { kept_as: None }) => (
            Text::new("Damaged.", "壊れていました。"),
            Text::new(
                format!("The damaged file could not be moved, so {file} is still in its place. It is not written over."),
                format!("壊れたファイルは移せなかったため、{file} のまま残っています。上書きはしません。"),
            ),
        ),
        Some(Cause::NotOpened) => (
            Text::new("Could not be opened (another program may be using it).", "開けませんでした（ほかのソフトが使っている場合など）。"),
            Text::new("The file is left where it is and is not written over.", "ファイルはそのまま残し、上書きはしません。"),
        ),
        Some(Cause::Missing { set_aside }) => {
            let what = if copy_unread {
                Text::new("Not found, and its copy could not be read.", "見つからず、控えも読めませんでした。")
            } else {
                Text::new("Not found.", "見つかりませんでした。")
            };
            let again = Text::new("It is made again the next time it is saved.", "次に保存したときに、また作られます。");
            if set_aside.is_empty() {
                return (what, again);
            }
            let shown = set_aside.iter().take(3).cloned().collect::<Vec<_>>();
            let more = set_aside.len() - shown.len();
            let (more_en, more_ja) = if more > 0 { (format!(" and {more} more"), format!("、ほか {more} 件")) } else { (String::new(), String::new()) };
            let kept = Text::new(
                format!("Files set aside earlier are kept: {}{more_en}.", shown.join(", ")),
                format!("前に脇へ移したファイルを残してあります（{}{more_ja}）。", shown.join("、")),
            );
            (what, join(&[again, kept]))
        }
        None => (Text::default(), Text::default()),
    }
}

fn file_part(id: PartId, state: &FileState) -> Part {
    let words = file_words(id);
    let action = (id == PartId::Settings && state.is_trouble()).then(|| "settings".to_string());
    let (status, detail) = match state {
        FileState::Ok => (RowStatus::Clear, Text::new("Read without a problem", "問題なく読めました")),
        FileState::Missing => (RowStatus::Clear, Text::new("Nothing saved yet", "まだ保存されていません")),
        FileState::UsedCopy { .. } | FileState::Damaged { .. } => {
            let (what, kept) = what_happened(state, words.file);
            let used = in_use(state, &words).unwrap_or_default();
            (RowStatus::Check, join(&[what, used, kept]))
        }
        FileState::Newer { format, .. } => {
            let what = Text::new(
                format!("Written by a newer Livecanary (format {format}). This version cannot read it."),
                format!("新しいバージョンのLivecanaryが書いたファイルです（形のバージョン {format}）。このバージョンでは読めません。"),
            );
            let kept = Text::new(format!("The file is kept as {}.format-{format}.", words.file), format!("ファイルは {}.format-{format} として残してあります。", words.file));
            let used = in_use(state, &words).unwrap_or_default();
            (RowStatus::Check, join(&[what, used, kept]))
        }
    };
    Part { id, status, detail, action }
}

pub fn build(inputs: &Inputs, now: DateTime<Local>) -> SelfCheck {
    let mut parts = Vec::new();

    parts.push(match inputs.fonts {
        None => Part {
            id: PartId::Fonts,
            status: RowStatus::NoData,
            detail: Text::new("Not checked yet. The window has not said which fonts it loaded.", "まだ確かめていません。窓から、読み込めた書体の知らせが届いていません。"),
            action: None,
        },
        Some((loaded, total)) if loaded == total => Part {
            id: PartId::Fonts,
            status: RowStatus::Clear,
            detail: Text::new(format!("All {total} loaded"), format!("{total}つすべて読み込めました")),
            action: None,
        },
        Some((loaded, total)) => Part {
            id: PartId::Fonts,
            status: RowStatus::Check,
            detail: Text::new(
                format!("{loaded} of {total} loaded. Text that needs the others is shown in the system font."),
                format!("{total}つのうち{loaded}つを読み込めました。読み込めなかった書体の文字は、OSの書体で表示しています。"),
            ),
            action: None,
        },
    });

    parts.push(if inputs.rules_loaded == 0 {
        Part {
            id: PartId::Rules,
            status: RowStatus::Check,
            detail: Text::new("No rule could be loaded. Nothing is judged.", "ルールを読み込めませんでした。判定は行っていません。"),
            action: None,
        }
    } else {
        Part {
            id: PartId::Rules,
            status: RowStatus::Clear,
            detail: Text::new(format!("{} loaded", inputs.rules_loaded), format!("{}件を読み込めました", inputs.rules_loaded)),
            action: None,
        }
    });

    parts.push(file_part(PartId::Settings, &inputs.settings));
    parts.push(file_part(PartId::Baseline, &inputs.baseline));
    let mut timeline = file_part(PartId::Timeline, &inputs.timeline);
    if let (Some(why), RowStatus::Clear) = (&inputs.timeline_not_saved, timeline.status) {
        timeline.status = RowStatus::Check;
        timeline.detail = Text::new(format!("The last save failed ({why}). Livecanary tries again at the next event."), format!("最後の保存に失敗しました（{why}）。次の出来事のときに、もう一度保存します。"));
    }
    parts.push(timeline);

    parts.push(match &inputs.folder {
        Ok(()) => Part { id: PartId::DataFolder, status: RowStatus::Clear, detail: Text::new("Can be written", "書き込めます"), action: None },
        Err(why) => Part {
            id: PartId::DataFolder,
            status: RowStatus::Check,
            detail: Text::new(
                format!("Cannot be written ({why}). Settings, the baseline and the timeline are not saved."),
                format!("書き込めません（{why}）。設定、基準、記録は保存されません。"),
            ),
            action: None,
        },
    });

    if inputs.look_failures > 0 {
        parts.push(Part {
            id: PartId::Looking,
            status: RowStatus::Check,
            detail: Text::new(
                format!("The last {} look(s) at this PC stopped part-way. Livecanary keeps trying. A record was kept.", inputs.look_failures),
                format!("直近の{}回、PCを読む処理が途中で止まりました。やり直しを続けています。記録を残しました。", inputs.look_failures),
            ),
            action: None,
        });
    }

    if let Some((tries, why)) = &inputs.window_not_made {
        parts.push(Part {
            id: PartId::Window,
            status: RowStatus::Check,
            detail: Text::new(
                format!("The window could not be made ({why}). Tried {tries} time(s). The tray icon and the checks carry on without it."),
                format!("窓を作れませんでした（{why}）。{tries}回試しました。トレイのアイコンと点検は、窓がなくても続けています。"),
            ),
            action: None,
        });
    }

    SelfCheck { checked_at: now.to_rfc3339_opts(SecondsFormat::Secs, false), parts }
}

fn file_notice(id: PartId, state: &FileState) -> Option<Notice> {
    let words = file_words(id);
    let used = in_use(state, &words)?;
    let name = match id {
        PartId::Settings => Text::new("settings file", "設定のファイル"),
        PartId::Baseline => Text::new("baseline", "基準のファイル"),
        _ => Text::new("timeline", "記録のファイル"),
    };
    let title = match (state, cause_of(state)) {
        (FileState::Newer { .. }, _) => Text::new(format!("The {} is from a newer Livecanary", name.en), format!("{}は、新しいバージョンのLivecanaryのものです", name.ja)),
        (_, Some(Cause::NotOpened)) => Text::new(format!("The {} could not be opened", name.en), format!("{}を開けませんでした", name.ja)),
        (_, Some(Cause::Missing { .. })) => Text::new(format!("The {} was not found", name.en), format!("{}が見つかりませんでした", name.ja)),
        _ => Text::new(format!("The {} was damaged", name.en), format!("{}が壊れていました", name.ja)),
    };
    let effect = match id {
        PartId::Baseline => Text::new("Only Changes is affected.", "影響があるのは「前回との違い」だけです。"),
        _ => Text::new("The checks below are not affected.", "下の点検には影響ありません。"),
    };
    Some(Notice { kind: "file".into(), title, text: join(&[used, effect]), action: "selfcheck".into() })
}

/// What to show first on the checklist. Empty when nothing about Livecanary needs a look.
/// `crash` is the newest crash record the user has not looked at yet. While a stream is live
/// or being recorded (`on_air`), nothing is shown: it waits until the stream is over.
pub fn notices(inputs: &Inputs, crash: Option<&CrashRecord>, on_air: bool) -> Vec<Notice> {
    let mut out = Vec::new();
    if on_air {
        return out;
    }

    if inputs.look_failures >= LOOK_FAILURES_TO_TELL {
        out.push(Notice {
            kind: "looking".into(),
            title: Text::new("Livecanary's checks keep stopping", "Livecanaryの点検が止まり続けています"),
            text: Text::new(
                "The results below may be old. Livecanary keeps trying. Records were kept on this PC. Nothing was sent.",
                "下の結果は古いかもしれません。やり直しを続けています。記録をこのPCに残しました。どこにも送っていません。",
            ),
            action: "crash".into(),
        });
    } else if let Some(record) = crash {
        let when = short_time(&record.at);
        out.push(Notice {
            kind: "crashed".into(),
            title: Text::new("Livecanary stopped unexpectedly", "Livecanaryが予期せず止まりました"),
            text: Text::new(
                format!("On {}. A record was kept on this PC. Nothing was sent.", when.en),
                format!("{} です。記録をこのPCに残しました。どこにも送っていません。", when.ja),
            ),
            action: "crash".into(),
        });
    }

    if let Err(why) = &inputs.folder {
        out.push(Notice {
            kind: "folder".into(),
            title: Text::new("Livecanary cannot save its files", "Livecanaryのファイルを保存できません"),
            text: Text::new(
                format!("Settings, the baseline and the timeline are not saved ({why}). The checks below are not affected."),
                format!("設定、基準、記録は保存されません（{why}）。下の点検には影響ありません。"),
            ),
            action: "selfcheck".into(),
        });
    }

    for (id, state) in [(PartId::Settings, &inputs.settings), (PartId::Baseline, &inputs.baseline), (PartId::Timeline, &inputs.timeline)] {
        out.extend(file_notice(id, state));
    }

    if inputs.rules_loaded == 0 {
        out.push(Notice {
            kind: "rules".into(),
            title: Text::new("Livecanary could not load its rules", "ルールを読み込めませんでした"),
            text: Text::new("Nothing is judged. The rows below do not mean that nothing was found.", "判定は行っていません。下の行は「何も見つからなかった」という意味ではありません。"),
            action: "selfcheck".into(),
        });
    }

    if let Some((loaded, total)) = inputs.fonts.filter(|(loaded, total)| loaded < total) {
        out.push(Notice {
            kind: "fonts".into(),
            title: Text::new("Some built-in fonts could not be loaded", "同梱の書体の一部を読み込めませんでした"),
            text: Text::new(
                format!("{loaded} of {total} loaded. Text is shown in the system font where needed. The checks below are not affected."),
                format!("{total}つのうち{loaded}つを読み込めました。足りない文字はOSの書体で表示しています。下の点検には影響ありません。"),
            ),
            action: "selfcheck".into(),
        });
    }

    out
}

/// When the saved baseline could not be read, the Changes row must not say "no baseline saved
/// yet": one was saved, and it could not be read.
pub fn note_baseline(report: &mut Report, baseline: &FileState) {
    if !baseline.is_trouble() || report.baseline_at.is_some() {
        return;
    }
    if let Some(row) = report.rows.iter_mut().find(|r| r.id == "changes") {
        row.status = RowStatus::NoData;
        row.summary = match (baseline, cause_of(baseline)) {
            (FileState::Newer { .. }, _) => Text::new("The saved baseline is from a newer Livecanary and could not be read", "保存した基準は新しいバージョンのLivecanaryのもので、読めませんでした"),
            (_, Some(Cause::NotOpened)) => Text::new("The saved baseline could not be opened", "保存した基準を開けませんでした"),
            (_, Some(Cause::Missing { .. })) => Text::new("The saved baseline was not found, and its copy could not be read", "保存した基準が見つからず、控えも読めませんでした"),
            _ => Text::new("The saved baseline was damaged and could not be read", "保存した基準は壊れていて、読めませんでした"),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crash::{new_record, Stage};
    use chrono::TimeZone;

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 4, 12, 0, 0).unwrap()
    }

    fn used_copy() -> FileState {
        let saved = Local.with_ymd_and_hms(2026, 12, 3, 21, 40, 0).unwrap().to_rfc3339();
        FileState::UsedCopy { why: "is not valid".into(), cause: Cause::Damaged { kept_as: Some("settings.json.damaged".into()) }, copy_saved_at: Some(saved) }
    }

    fn part(check: &SelfCheck, id: PartId) -> &Part {
        check.parts.iter().find(|p| p.id == id).expect("the part is listed")
    }

    #[test]
    fn a_healthy_start_has_six_clear_parts_and_nothing_to_show() {
        let inputs = Inputs::healthy(6);
        let check = build(&inputs, now());
        assert_eq!(check.parts.len(), 6);
        assert!(check.parts.iter().all(|p| p.status == RowStatus::Clear));
        assert!(notices(&inputs, None, false).is_empty());
    }

    #[test]
    fn fonts_are_not_called_clear_before_the_window_has_said() {
        let inputs = Inputs { fonts: None, ..Inputs::healthy(6) };
        assert_eq!(part(&build(&inputs, now()), PartId::Fonts).status, RowStatus::NoData);
        assert!(notices(&inputs, None, false).is_empty(), "not knowing yet is not a problem to announce");
    }

    #[test]
    fn missing_fonts_are_said_and_do_not_stop_anything() {
        let inputs = Inputs { fonts: Some((4, 6)), ..Inputs::healthy(6) };
        assert_eq!(part(&build(&inputs, now()), PartId::Fonts).status, RowStatus::Check);
        let shown = notices(&inputs, None, false);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].kind, "fonts");
    }

    #[test]
    fn a_damaged_settings_file_names_the_copy_and_its_time() {
        let inputs = Inputs { settings: used_copy(), ..Inputs::healthy(6) };
        let check = build(&inputs, now());
        let settings = part(&check, PartId::Settings);
        assert_eq!(settings.status, RowStatus::Check);
        assert_eq!(settings.action.as_deref(), Some("settings"));
        assert_eq!(settings.detail.en, "Damaged. Livecanary is using the copy saved on 12-03 21:40. The damaged file is kept as settings.json.damaged.");
        assert_eq!(settings.detail.ja, "壊れていました。12月3日 21:40 に保存した控えを使っています。壊れたファイルは settings.json.damaged として残してあります。");

        let shown = notices(&inputs, None, false);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].title.en, "The settings file was damaged");
        assert_eq!(shown[0].text.en, "Livecanary is using the copy saved on 12-03 21:40. The checks below are not affected.");
        assert_eq!(shown[0].action, "selfcheck");
    }

    #[test]
    fn each_cause_is_said_as_it_happened() {
        let saved = Some(Local.with_ymd_and_hms(2026, 12, 3, 21, 40, 0).unwrap().to_rfc3339());
        let with = |cause: Cause| Inputs { settings: FileState::UsedCopy { why: String::new(), cause, copy_saved_at: saved.clone() }, ..Inputs::healthy(6) };
        let said = |inputs: &Inputs| (part(&build(inputs, now()), PartId::Settings).detail.clone(), notices(inputs, None, false)[0].title.clone());

        // The second damaged file is named where it really is.
        let (detail, title) = said(&with(Cause::Damaged { kept_as: Some("settings.json.damaged.2".into()) }));
        assert_eq!(detail.ja, "壊れていました。12月3日 21:40 に保存した控えを使っています。壊れたファイルは settings.json.damaged.2 として残してあります。");
        assert_eq!(title.ja, "設定のファイルが壊れていました");

        let (detail, _) = said(&with(Cause::Damaged { kept_as: None }));
        assert_eq!(detail.ja, "壊れていました。12月3日 21:40 に保存した控えを使っています。壊れたファイルは移せなかったため、settings.json のまま残っています。上書きはしません。");

        // A file that could not be opened is not called damaged, and was not moved.
        let (detail, title) = said(&with(Cause::NotOpened));
        assert_eq!(detail.en, "Could not be opened (another program may be using it). Livecanary is using the copy saved on 12-03 21:40. The file is left where it is and is not written over.");
        assert_eq!(detail.ja, "開けませんでした（ほかのソフトが使っている場合など）。12月3日 21:40 に保存した控えを使っています。ファイルはそのまま残し、上書きはしません。");
        assert_eq!(title.ja, "設定のファイルを開けませんでした");
        assert!(!detail.en.contains("amaged"));

        // The start after one that set the file aside: the copy is still in use, and said so.
        let (detail, title) = said(&with(Cause::Missing { set_aside: vec![] }));
        assert_eq!(detail.ja, "見つかりませんでした。12月3日 21:40 に保存した控えを使っています。次に保存したときに、また作られます。");
        assert_eq!(title.ja, "設定のファイルが見つかりませんでした");
        // What an earlier start set aside is still named.
        let (detail, _) = said(&with(Cause::Missing { set_aside: vec!["settings.json.damaged".into(), "settings.json.format-2".into()] }));
        assert_eq!(detail.ja, "見つかりませんでした。12月3日 21:40 に保存した控えを使っています。次に保存したときに、また作られます。前に脇へ移したファイルを残してあります（settings.json.damaged、settings.json.format-2）。");
        assert_eq!(detail.en, "Not found. Livecanary is using the copy saved on 12-03 21:40. It is made again the next time it is saved. Files set aside earlier are kept: settings.json.damaged, settings.json.format-2.");
        let many = (1..=5).map(|n| format!("settings.json.damaged.{n}")).collect();
        assert!(said(&with(Cause::Missing { set_aside: many })).0.ja.contains("settings.json.damaged.3、ほか 2 件）"));

        let inputs = Inputs { settings: FileState::Damaged { why: String::new(), cause: Cause::Missing { set_aside: vec![] } }, ..Inputs::healthy(6) };
        assert!(part(&build(&inputs, now()), PartId::Settings).detail.ja.starts_with("見つからず、控えも読めませんでした。"));
    }

    #[test]
    fn with_no_copy_the_defaults_are_named() {
        let inputs = Inputs { settings: FileState::Damaged { why: "is not valid".into(), cause: Cause::Damaged { kept_as: Some("settings.json.damaged".into()) } }, ..Inputs::healthy(6) };
        assert!(part(&build(&inputs, now()), PartId::Settings).detail.en.contains("default settings"));
        assert!(notices(&inputs, None, false)[0].text.en.starts_with("Livecanary is using the default settings."));
    }

    #[test]
    fn a_file_from_a_newer_version_is_not_called_damaged() {
        let inputs = Inputs { baseline: FileState::Newer { format: 2, used_copy: false, copy_saved_at: None }, ..Inputs::healthy(6) };
        let detail = part(&build(&inputs, now()), PartId::Baseline).detail.en.clone();
        assert!(detail.contains("newer Livecanary (format 2)") && detail.contains("baseline.json.format-2"), "{detail}");
        let shown = notices(&inputs, None, false);
        assert_eq!(shown[0].title.en, "The baseline is from a newer Livecanary");
        assert!(shown[0].text.en.contains("Only Changes is affected."));
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_said() {
        let inputs = Inputs { folder: Err("access denied".into()), ..Inputs::healthy(6) };
        assert_eq!(part(&build(&inputs, now()), PartId::DataFolder).status, RowStatus::Check);
        assert_eq!(notices(&inputs, None, false)[0].kind, "folder");
    }

    #[test]
    fn a_timeline_that_could_not_be_saved_is_said() {
        let inputs = Inputs { timeline_not_saved: Some("disk full".into()), ..Inputs::healthy(6) };
        let timeline = part(&build(&inputs, now()), PartId::Timeline).clone();
        assert_eq!(timeline.status, RowStatus::Check);
        assert!(timeline.detail.en.contains("disk full"));
    }

    #[test]
    fn no_rules_is_never_shown_as_nothing_found() {
        let inputs = Inputs { rules_loaded: 0, ..Inputs::healthy(0) };
        assert_eq!(part(&build(&inputs, now()), PartId::Rules).status, RowStatus::Check);
        assert_eq!(notices(&inputs, None, false)[0].kind, "rules");
    }

    #[test]
    fn a_new_crash_record_is_shown_with_its_time() {
        let at = Local.with_ymd_and_hms(2026, 12, 3, 21, 14, 0).unwrap();
        let record = new_record(at, "0.5.0", Stage::Reading, "boom", None, None);
        let shown = notices(&Inputs::healthy(6), Some(&record), false);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].kind, "crashed");
        assert_eq!(shown[0].text.en, "On 12-03 21:14. A record was kept on this PC. Nothing was sent.");
        assert_eq!(shown[0].text.ja, "12月3日 21:14 です。記録をこのPCに残しました。どこにも送っていません。");
        assert_eq!(shown[0].action, "crash");
    }

    #[test]
    fn a_window_that_could_not_be_made_is_listed_with_the_reason() {
        let inputs = Inputs { window_not_made: Some((3, "The requested resource is in use.".into())), ..Inputs::healthy(6) };
        let check = build(&inputs, now());
        let window = part(&check, PartId::Window);
        assert_eq!(window.status, RowStatus::Check);
        assert!(window.detail.en.contains("in use") && window.detail.en.contains("Tried 3 time(s)"));
        assert_eq!(build(&Inputs::healthy(6), now()).parts.len(), 6, "not listed when the window was made");
    }

    #[test]
    fn nothing_is_shown_while_live_or_recording() {
        let at = Local.with_ymd_and_hms(2026, 12, 3, 21, 14, 0).unwrap();
        let record = new_record(at, "0.5.0", Stage::Reading, "boom", None, None);
        let inputs = Inputs { settings: used_copy(), look_failures: 3, folder: Err("access denied".into()), ..Inputs::healthy(6) };
        assert!(notices(&inputs, Some(&record), true).is_empty());
        assert!(!notices(&inputs, Some(&record), false).is_empty());
    }

    #[test]
    fn a_baseline_that_could_not_be_read_is_not_called_not_saved() {
        use crate::facts::FactSheet;
        let sheet = FactSheet::new("windows", "2026-12-04T12:00:00+09:00");
        let mut report = crate::report::build(&sheet, &[], None, &[], now());
        note_baseline(&mut report, &FileState::Missing);
        assert_eq!(report.rows.iter().find(|r| r.id == "changes").unwrap().summary.en, "No baseline saved yet");
        note_baseline(&mut report, &FileState::Damaged { why: "is not valid".into(), cause: Cause::Damaged { kept_as: Some("baseline.json.damaged".into()) } });
        let row = report.rows.iter().find(|r| r.id == "changes").unwrap();
        assert_eq!(row.status, RowStatus::NoData);
        assert_eq!(row.summary.en, "The saved baseline was damaged and could not be read");
    }

    #[test]
    fn one_or_two_failed_looks_are_listed_but_not_announced() {
        let inputs = Inputs { look_failures: 2, ..Inputs::healthy(6) };
        assert_eq!(part(&build(&inputs, now()), PartId::Looking).status, RowStatus::Check);
        assert!(notices(&inputs, None, false).is_empty());
    }

    #[test]
    fn three_failed_looks_in_a_row_are_announced_once() {
        let at = Local.with_ymd_and_hms(2026, 12, 4, 11, 59, 0).unwrap();
        let record = new_record(at, "0.5.0", Stage::Reading, "boom", None, None);
        let inputs = Inputs { look_failures: 3, ..Inputs::healthy(6) };
        let shown = notices(&inputs, Some(&record), false);
        assert_eq!(shown.iter().map(|n| n.kind.as_str()).collect::<Vec<_>>(), vec!["looking"], "not also as a crash");
    }
}
