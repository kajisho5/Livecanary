# Test fixtures

Everything here is synthetic. The line shapes follow public OBS Studio log excerpts and the
documented output of `Get-PnpDevice`, `pmset` and `system_profiler`, but every device
name is made up (Delta Capture 4K, Nimbus Audio 8, Orbit Cam S). No file here came from a real
machine.

The real commands are exercised on GitHub's Windows and macOS runners by the `probe` job. Power
settings and audio endpoints are read through the Windows API; `tests/windows_real.rs` runs those
reads on the Windows runner.
