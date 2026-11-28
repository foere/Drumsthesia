# Roadmap

Goal: a free, open-source drum practice app for electronic kits. The core loop is pick a lesson or song, play along, get told exactly how you did, and improve.

## Milestone 1: Feedback loop *(in testing)*
- [x] Timing judgement per hit (Perfect / Good / OK / Miss / Extra) with ms early/late
- [x] Live score, accuracy and combo; end-of-song summary with rush/drag tendency
- [x] Hit marks coloured by judgement
- [x] Restart key (R)
- [x] User pad remapping via `input_note_map` in settings, with an on-screen hint for unknown pads (first step on upstream #2)
- [x] Fix: crash on startup when the OS MIDI service is unavailable
- [x] Fix: crash on sparse drum-only files / lots of extra hits (GPU buffer overflow)
- [x] CI: working Windows / macOS / Linux builds on every push
- [x] Settings menu scrolls on small screens (upstream #16, PR #17 by Ivan Punko)
- [ ] Tester sign-off (see [TESTING.md](TESTING.md))

## Milestone 2: Make it usable without editing files
- **Configurable lanes** (upstream #1) and an in-app **pad mapping screen** (upstream #2): "hit your snare now…" to learn each pad, with presets for common kits (Roland, Alesis, Yamaha)
- In-app **latency calibration**: tap along to clicks to set the offset automatically
- **Best score per song**, stored locally
- Practice tools: **loop a section** (A/B markers, upstream #19) and **auto speed-up**, e.g. start at 70% and raise the speed after each clean pass
- Settings stored in a proper per-app folder (Linux currently shares `~/.config/neothesia` with the original piano app, and macOS writes inside the app bundle)

## Milestone 3: Content & UI refresh
- **Song/lesson library screen** instead of a bare file picker. Show recently played songs and best scores.
- Bundled starter lessons: basic grooves, fills and rudiments, as MIDI files we write ourselves so there are no licensing issues
- Support Guitar Pro / MusicXML import directly, removing the "export to MIDI first" step
- Upgrade the UI stack (iced, wgpu and winit are pinned to 2023 versions) to unlock a modern UI and easier contributions
- Show **tempo and time signature**, plus a stronger beat/bar grid (upstream #14, #12)
- Optional **count-in** bar before the song starts (from upstream #13)
- Mouse-friendly controls on the playing screen (play/pause, speed and loop buttons) to match the keyboard shortcuts

## Later / ideas
- Practice stats over time (minutes practised, accuracy trend)
- Dynamics feedback (velocity accuracy, ghost notes and accents)
- Notation view as an alternative to the note highway (upstream #4)
- Play along to real audio (mp3/ogg) or a synced video instead of MIDI instruments (upstream #3, #18)
- 3D "falling notes" perspective view, like rhythm games (upstream #9)
- VST/CLAP plugin drum sounds (upstream #8); web/WASM version (upstream #10)
- Signed installers for macOS/Windows

"Upstream #N" refers to issues on the original repo, github.com/rwtnb/Drumsthesia.

## Open questions
- Project name and home: keep "Drumsthesia" as a fork, or rebrand? Contact the original author (rwtnb) about maintainership. The author has said forks are welcome (upstream #20).
- Timing windows (currently ±35 / 75 / 120 ms): tune from tester feedback.
