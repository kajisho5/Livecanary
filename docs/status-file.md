# The status file (`status.json`)

Livecanary writes its current result into one small file, so that another program on the same
PC can read it. Livecarrier reads it in its check before a stream starts. Nothing is sent
anywhere, and Livecanary does not look for, start or talk to any other program: it only writes
the file. With no reader on the PC, nothing else about Livecanary changes.

## Where it is

In Livecanary's own data folder, next to `timeline.json`:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\com.seventhwell.livecanary\` |
| macOS | `~/Library/Application Support/com.seventhwell.livecanary/` |

The file name is `status.json`. Nothing is written outside this folder.

## When it is written

Every time Livecanary looks at the PC (every few seconds while it runs). The file is first
written under another name (`status.json.tmp`) and then moved into place, so a reader never
sees a half-written file.

If the file cannot be written, Livecanary keeps running and puts the reason into its own record
(the timeline) once. It tries again at the next look. A reader on Windows should open the file,
read it and close it straight away: a file that is held open can make the next write fail.

Livecanary does not delete the file when it quits. A reader must use `written_at` to tell an
old file from a current one.

## Shape (`format` 1)

```json
{
  "format": 1,
  "app_version": "0.3.0",
  "written_at": "2026-12-04T19:30:05+09:00",
  "checked_at": "2026-12-04T19:30:05+09:00",
  "level": "look",
  "findings": [
    {
      "id": "win-usb-selective-suspend",
      "level": "look",
      "text": {
        "en": "USB power saving is on",
        "ja": "USBの省電力が有効です"
      }
    }
  ]
}
```

| Field | Type | Meaning |
|---|---|---|
| `format` | number | The number of this shape. `1` for everything on this page. |
| `app_version` | text | The Livecanary version that wrote the file. |
| `written_at` | text | When the file was written. Local time with offset (RFC 3339). |
| `checked_at` | text | When Livecanary last looked at the PC. Local time with offset (RFC 3339). |
| `level` | text | The result as a whole: `clear`, `look`, `alert` or `unknown`. See below. |
| `findings` | list | The rules that found something. Empty when none did. |
| `findings[].id` | text | The rule's `id`, the same as the file name in [`rules/`](../rules). |
| `findings[].level` | text | `info`, `look` or `alert`. |
| `findings[].text.en`, `.ja` | text | The rule's title: one short sentence in English and in Japanese. |

### `level`

| Value | Meaning |
|---|---|
| `alert` | A problem right now (red in the window). |
| `look` | Something to check before going live (amber in the window). |
| `unknown` | Nothing was found, but at least one rule for this PC could not be judged because a fact it needs could not be read. This is **not** "clear". |
| `clear` | Every rule for this PC could be judged, and nothing needs a look. |

The first that applies, from the top, is used. `clear` means no sign of trouble was found by the
rules Livecanary has. It is not a guarantee.

`level` covers everything the window shows, which is more than the rules: a device that dropped
out, or a change from the saved baseline that needs a look, also raises it. `findings` lists
rule results only. So `level` can be `look` or `alert` while `findings` is empty; the details
are in the Livecanary window.

A finding with level `info` does not raise `level`.

## What is never in the file

- The stream key. Livecanary never reads it.
- Anything about the devices on the PC: no names, no identifiers, no driver details.
- The PC's name, the user's name, or any path.

Only rule results are written: a rule's `id`, its level and its fixed title.

## Changing the shape

**Raise `format` whenever the shape changes**: a field is removed or renamed, a field's type or
meaning changes, or a value of `level` is removed or changes meaning. Describe the new shape on
this page and keep the old one below it.

A reader must check `format` first and treat a number it does not know as "cannot read", never
as "clear".
