# Roadmap

Goal: a free, open-source drum practice app for electronic kits. The core loop is pick a lesson or song, play along, get told exactly how you did, and improve.

## Milestone 1: Feedback loop *(in testing)*
- [x] Timing judgement per hit (Perfect / Good / OK / Miss / Extra) with ms early/late
- [x] Live score, accuracy and combo; end-of-song summary with rush/drag tendency
- [x] Hit marks coloured by judgement
- [x] Restart key (R)
- [x] User pad remapping via `input_note_map` in settings, with an on-screen hint for unknown pads
- [x] Fix: crash on startup when the OS MIDI service is unavailable
- [x] Fix: crash on sparse drum-only files / lots of extra hits (GPU buffer overflow)
- [x] CI: working Windows / macOS / Linux builds on every push
- [ ] Tester sign-off (see [TESTING.md](TESTING.md))

## Milestone 2: Make it usable without editing files
- In-app **pad mapping screen**: "hit your snare now…" to learn each pad, with presets for common kits (Roland, Alesis, Yamaha)
- In-app **latency calibration**: tap along to clicks to set the offset automatically
- **Best score per song**, stored locally
- Practice tools: **loop a section** (A/B markers) and **auto speed-up**, e.g. start at 70% and raise the speed after each clean pass
- Settings stored in a proper per-app folder (Linux currently shares `~/.config/neothesia` with the original piano app, and macOS writes inside the app bundle)

## Milestone 3: Content & UI refresh
- **Song/lesson library screen** instead of a bare file picker. Show recently played songs and best scores.
- Bundled starter lessons: basic grooves, fills and rudiments, as MIDI files we write ourselves so there are no licensing issues
- Support Guitar Pro / MusicXML import directly, removing the "export to MIDI first" step
- Upgrade the UI stack (iced, wgpu and winit are pinned to 2023 versions) to unlock a modern UI and easier contributions
- Mouse-friendly controls on the playing screen (play/pause, speed and loop buttons) to match the keyboard shortcuts

## Later / ideas
- Practice stats over time (minutes practised, accuracy trend)
- Dynamics feedback (velocity accuracy, ghost notes and accents)
- Notation view as an alternative to the note highway
- Signed installers for macOS/Windows

## Open questions
- Project name and home: keep "Drumsthesia" as a fork, or rebrand? Contact the original author (rwtnb) about maintainership.
- Timing windows (currently ±35 / 75 / 120 ms): tune from tester feedback.
