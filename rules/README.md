# Rules

One JSON file per rule. A rule turns confirmed facts into a finding. It is data only.

```json
{
  "id": "win-usb-selective-suspend",
  "pillar": "settings",
  "os": "windows",
  "obs": ">=33.0.0, <34.0.0",
  "when": [{ "fact": "power.usb_selective_suspend_ac", "op": "eq", "value": 1 }],
  "level": "warn",
  "title": { "en": "...", "ja": "..." },
  "message": { "en": "...", "ja": "..." },
  "fix": [{ "en": "...", "ja": "..." }],
  "open": "windows-power-options",
  "sources": ["https://..."],
  "checked": "2026-12-04"
}
```

- `pillar`: `compat` (devices and drivers), `settings`, or `signs` (shown in the early signs row).
- `os`: `windows`, `macos` or `any`. `obs` is optional.
- `when`: every condition must hold. `op` is `eq`, `ne` or `in`. A condition on a fact that was
  not confirmed never holds, so an unknown never triggers a rule.
- `level`: `info`, `warn` or `critical`. Use `critical` only when the sources say that video or
  audio stops or OBS crashes, and the facts show this PC is in that state.
- `message`: say what the sources support and no more. "Can cause", not "will cause".
- `sources`: at least one `https://` address. Required.
- `checked`: the date you last read the sources. Required. After a year the rule is shown as stale.
- `open`: optional name of a settings screen. The app keeps its own fixed list of what it can open.
- `names`: optional name of a fact that holds a list of device names. The names are shown with
  the finding, so the user can see which devices it is about.

`cargo test -p livecanary-core` rejects a rule that breaks these. New rule files also need a line
in `BUNDLED` in `crates/core/src/rules.rs`.
