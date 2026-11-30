# Performance

Measurements on Windows (milestone 7). The goal from the plan: about 0%
CPU while hidden, and a small install.

## How it was measured

- The release build (`npm run tauri build -- --no-bundle`: `opt-level = "s"`,
  LTO, one codegen unit, `panic = "abort"`, stripped).
- Started and left in the tray, the wheel never opened.
- `typeperf` sampled `% Processor Time` and `Working Set - Private` of
  `vrrl.exe` and its WebView2 processes (found by `Creating Process ID`)
  every 10 s for 6 minutes. The first minute, while it starts, is left out.
- CPU is a share of the whole machine (8 logical processors). Task
  Manager's "Memory" column is the private working set.

## Results (2026-11-30)

| | Size |
|---|---|
| `vrrl.exe` | 5.1 MB (5,086,720 bytes) |
| Installer | not built yet (bundling downloads NSIS) |

| Process | CPU, average | CPU, highest sample | Private memory |
|---|---|---|---|
| `vrrl.exe` | 0.061% | 0.234% | 17.5 MB |
| WebView2 browser process | 0.005% | 0.059% | 11.6 MB |
| WebView2 children (5) | 0.000–0.001% | 0.019% | 17.3 MB together |
| **Total** | **0.067%** | | **46.3 MB** |

- The WebView2 processes are idle: the wheel's page runs no timers while
  hidden.
- `vrrl.exe` is 0 in many samples and spikes to 0.2% (1.9% of one
  processor) in others, with no timer of its own. The likely cause is the
  low-level mouse hook, which Windows calls for every mouse event while a
  hold button is chosen; the samples weren't taken with the button set to
  None, so that's not confirmed.

Checked by hand in Task Manager: 13.8 MB for vrrl at idle, in line with
the 17.5 MB private memory of `vrrl.exe` above (the WebView2 processes are
counted apart).

## Still to measure

- The hidden wheel's memory after it has been opened and closed once, when
  the WebView2 memory target goes to low, against the 46 MB above. Opening
  the wheel covers the screen, so this needs someone at the computer.
- `vrrl.exe` with the mouse button set to None, to confirm the hook
  explains its spikes.
- The installer's size (`npm run tauri build`).
