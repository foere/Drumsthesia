# Drumsthesia - Rock out on your electronic drum kit!

Drumsthesia is the perfect tool for begginer drummers who want to take their skills to the next level. With Drumsthesia, you can play along with your favorite songs by loading MIDI files and seeing exactly what notes to play on the screen. Our built-in synthesizer brings your beats to life, or you can output the MIDI signals to your favorite DAW (Reaper, GarageBand, Ableton) and play with your favorite plugins.

**Demo:** [Check out the demo video on YouTube!](https://youtu.be/cx1214efD6o)

**Download:** [Get the latest release on our Releases Page](https://github.com/rwtnb/Drumsthesia/releases)

Drumsthesia is available for MacOS, Linux (untested), and Windows (untested). 
**PS:** If you're downloading the Linux or Windows binaries, you'll have to also download the [SoundFont](https://github.com/rwtnb/Drumsthesia/raw/main/Arachno%20SoundFont%20-%20Version%201.0.sf2) file for the synthesizer.

## Features

**Timing Feedback & Scoring:**
Every hit is judged against the chart as Perfect, Good, OK or Miss, and you can see how many milliseconds early or late you were. Hits that don't match a note count as Extra. A live score, accuracy and combo are shown while you play. At the end of the song you get a summary, including whether you tend to rush or drag. Timing windows stay the same in real time when you slow a song down, so practising slowly still trains accuracy.

**Metronome:**
A metronome is the perfect tool to help you keep in time. You'll always be on the beat.

**Wait For Notes:**
Drumsthesia automatically pauses the song until you've hit the expected notes. This allows you to learn at your own pace and master each section before moving on.

**Synthesizer:**
Drumsthesia includes a powerful [built-in SoundFont2 synthesizer](https://github.com/PolyMeilex/OxiSynth), providing high-quality sound for your drum practice. You can also output MIDI events to your DAW(Reaper, GarageBand, Ableton...) or other MIDI devices for an even more realistic experience.

**Volume Control:**
Control the volume of the drums and music separately, so you can focus on what you need to hear. You can even mute your drum notes or the guide notes to customize your practice experience.

**Controllable Playback Speed:**
Change the playback speed of the song to suit your learning pace. With adjustable speed using up/down arrows, you can slow down the song to learn at your own pace, or speed it up to challenge yourself.

### Screenshots

![menu](./docs/assets/menu.png)

**Horizontal Layout**
![playing horizontal](./docs/assets/playing.png)

**Vertical Layout**
![playing vertical](./docs/assets/playing_vertical.png)

## How to use

Drumsthesia is incredibly easy to use! Here's a quick guide to get you started:

 - Download a GuitarPro (.gp5) file from the internet, such as from [songsterr.com](https://songsterr.io).
 - Export the file as a MIDI (.mid) file using GuitarPro or MuseScore. This will allow you to open the file in Drumsthesia.
 - Start Drumsthesia and open the MIDI file you just exported. The app will automatically isolate the notes of the drum track for you to play along with.
 - Use the built-in metronome to help you keep in time, and adjust the volume of the drums and music separately to create the perfect practice environment.
 - If you need to customize your practice experience, you can mute your user drum notes or the guide notes, and even adjust the playback speed to your learning pace.
 - Enjoy!

### Keybindings

| Key               |	Function                                                       |
|-------------------|----------------------------------------------------------------|
| Up/Down Arrows    |	Control playback speed                                         |
| Space             |	Play/pause                                                     |
| F	                | Enter fullscreen mode (rock on!)                               |
| S	                | Enter settings screen (customize your Drumsthesia experience!) |
| Enter/Return      | Confirm actions (keep those beats coming!)                     |
| Esc	              | Go back (but why would you want to leave the jam?)             |
| Left/Right arrows	| Rewind or forward the track (holding shift makes it faster)    |
| R                 | Restart the song and reset the score                           |
| -/+               | Adjust latency offset (hold shift for bigger steps)            |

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
 - Build the project: `cargo build --release`
 - Or just run: `cargo run --release`

If you encounter any issues, feel free to create an issue.

## Acknowledgements

Drumsthesia was born from the rockin' inspiration (and source code) of [Neothesia](https://github.com/PolyMeilex/Neothesia), a synthesia-like software for piano players. We've also got to give a shoutout to the [Arachno SoundFont](https://www.arachnosoft.com/main/soundfont.php) project for providing the default soundfont used in Drumsthesia. Keep on rockin', friends!
