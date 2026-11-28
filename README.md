# Drumsthesia - Rock out on your electronic drum kit!

Drumsthesia is the perfect tool for begginer drummers who want to take their skills to the next level. With Drumsthesia, you can play along with your favorite songs by loading MIDI files and seeing exactly what notes to play on the screen. Our built-in synthesizer brings your beats to life, or you can output the MIDI signals to your favorite DAW (Reaper, GarageBand, Ableton) and play with your favorite plugins.

**Demo:** [Check out the demo video on YouTube!](https://youtu.be/cx1214efD6o)

**Download:** [Get the latest release on our Releases Page](https://github.com/rwtnb/Drumsthesia/releases)

Drumsthesia is available for MacOS, Linux (untested), and Windows (untested). 
**PS:** If you're downloading the Linux or Windows binaries, you'll have to also download the [SoundFont](https://github.com/rwtnb/Drumsthesia/raw/main/Arachno%20SoundFont%20-%20Version%201.0.sf2) file for the synthesizer.

## Features

**Timing Feedback & Scoring:**
Every hit is judged against the chart as Perfect, Good, OK or Miss, and you can see how many milliseconds early or late you were. Hits that don't match a note count as Extra. A live score, accuracy and combo are shown while you play. At the end of the song you get a summary, including whether you tend to rush or drag. Timing windows stay the same in real time when you slow a song down, so practising slowly still trains accuracy.

**Best Scores:**
Your best complete run of every song and lesson is saved. Faster runs rank above slower ones.

**Lessons & Songs Library:**
11 built-in starter lessons: rock grooves, 16th-note hats, disco, a tom fill, two snare rudiments, a 12/8 shuffle, a 3/4 waltz and a cross-stick groove. They sit alongside your recently opened MIDI files, each showing your best score.

**Loop a Section & Auto Speed-Up:**
Mark a loop start and end to drill a fill or a tricky bar. Each pass is scored on its own. With auto speed-up on, the speed goes up 5% every time you nail a pass (90%+), until you're at full speed.

**Pad Setup & Latency Calibration:**
Teach the app your kit by hitting each pad. You can reorder lanes to match your setup and merge lanes, e.g. if you have one crash. Calibration measures your system's audio and MIDI delay so judgements are fair.

**Count-In, Metronome & Grid:**
A one-bar count-in before each song, and a metronome that follows the song's time signature (including 6/8 and 12/8). Beat and bar lines on the note highway, plus the tempo and time signature on screen.

**Wait For Notes:**
Drumsthesia automatically pauses the song until you've hit the expected notes. This allows you to learn at your own pace and master each section before moving on.

**Synthesizer:**
Drumsthesia includes a powerful [built-in SoundFont2 synthesizer](https://github.com/PolyMeilex/OxiSynth), providing high-quality sound for your drum practice. You can also output MIDI events to your DAW (Reaper, GarageBand, Ableton...) or other MIDI devices for an even more realistic experience.

**Volume Control:**
Control the volume of the drums and music separately, so you can focus on what you need to hear. You can even mute your drum notes or the guide notes to customize your practice experience.

**Controllable Playback Speed:**
Slow a song down to learn it, or speed it up to challenge yourself, with the on-screen buttons or the Up/Down arrows.

### Screenshots

![menu](./docs/assets/menu.png)

**Horizontal Layout**
![playing horizontal](./docs/assets/playing.png)

**Vertical Layout**
![playing vertical](./docs/assets/playing_vertical.png)

## How to use

Drumsthesia is incredibly easy to use! Here's a quick guide to get you started:

 - New to the app? Start with the built-in lessons under **Lessons & Songs**, and run **Pad Setup** once to set up your kit and calibrate latency.
 - For your own songs, use **Open File** with a Guitar Pro file (`.gp`, `.gp5`, `.gp4`, `.gp3`, `.gpx`), e.g. from [songsterr.com](https://songsterr.io), or a MIDI file (`.mid`). Repeats and 1st/2nd-time endings, tempo changes and time signatures are all handled, and the other instruments play along with you.
 - The app automatically picks out the drum track for you to play along with.
 - Use the built-in metronome to help you keep in time, and adjust the volume of the drums and music separately to create the perfect practice environment.
 - If you need to customize your practice experience, you can mute your user drum notes or the guide notes, and even adjust the playback speed to your learning pace.
 - Enjoy!

### Controls

Everything on the playing screen is available from the buttons along the bottom. These keyboard shortcuts do the same:

| Key               | Function                                                       |
|-------------------|----------------------------------------------------------------|
| Space             | Play/pause                                                     |
| R                 | Restart the song and reset the score                           |
| Up/Down arrows    | Playback speed (hold Shift for bigger steps)                   |
| Left/Right arrows | Rewind or fast-forward (hold Shift to go faster)               |
| [ and ]           | Set the loop start / end at the current position               |
| L                 | Clear the loop                                                 |
| A                 | Toggle auto speed-up while looping                             |
| - / +             | Adjust latency offset (hold Shift for bigger steps)            |
| F                 | Fullscreen                                                     |
| Esc               | Go back                                                        |

In the main menu: `L` opens Lessons & Songs, `P` opens Pad Setup, `S` opens Settings and Enter plays the selected song.

### Setting up your kit (Pad Setup)

Open **Pad Setup** from the main menu (or press `P`). Select a lane, then hit the pad, or each zone of it (head, rim, edge), that should play it. You can also:

- **Reorder lanes** with Shift+Up/Down to match how your kit is laid out.
- **Merge lanes** with `M`, e.g. if you have one crash but songs use two. Put Crash 2 below Crash 1 and press `M`, and both count as Crash 1.
- **Test** with `T`: hit pads to see which lane they play.
- **Calibrate latency** with `C`: hit any pad along with 16 clicks. The app measures how late your hits arrive (audio + MIDI delay) and sets the timing offset for you. You can fine-tune it during a song with `-`/`+`.

If you hit an unassigned pad during a song, the app shows its MIDI note number. Under the hood, assignments are stored in `settings.ron` as `input_note_map` (kit note → General MIDI note), `lane_order` and `merged_lanes`, so they can also be edited by hand. The settings file is `%APPDATA%\Drumsthesia\settings.ron` on Windows, `~/.config/drumsthesia/settings.ron` on Linux, and `~/Library/Application Support/Drumsthesia/settings.ron` on macOS. It's written when the app quits.

The lane notes are: kick 35/36, snare 38/40, closed hi-hat 42/22, open hi-hat 46/26, pedal hi-hat 44, high tom 48/50, mid tom 47/45, low tom 41/43, crash 1 49/55, crash 2 57/52, ride 51/59 and ride bell 53.

## Contributing

Hey, you're already jammin' with Drumsthesia - why not help us make it even better? We welcome any contributions, big or small, so feel free to pick up an issue or create a new one. Before submitting a pull request, make sure you've thoroughly tested your code (and maybe even played a sick drum solo to celebrate).

### Building from source

 - Clone the repository: `git clone https://github.com/rwtnb/Drumsthesia.git`
 - Navigate to the project directory: `cd Drumsthesia`
 - On Linux, install the build dependencies first, e.g. on Ubuntu/Debian: `sudo apt install libasound2-dev libgtk-3-dev libudev-dev`. The app also needs `libxkbcommon-x11` at runtime, which desktop systems already have.
 - Build the project: `cargo build --release`
 - Or just run: `cargo run --release`

If you encounter any issues, feel free to create an issue.

## Acknowledgements

Drumsthesia was born from the rockin' inspiration (and source code) of [Neothesia](https://github.com/PolyMeilex/Neothesia), a synthesia-like software for piano players. We've also got to give a shoutout to the [Arachno SoundFont](https://www.arachnosoft.com/main/soundfont.php) project for providing the default soundfont used in Drumsthesia. Keep on rockin', friends!
