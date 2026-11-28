# Tester checklist: scoring milestone

Thanks for testing! You'll need an electronic drum kit connected over USB/MIDI, and a MIDI file with a drum track (any song exported from Guitar Pro / MuseScore, or the simple beat in `lib-midi/test-data/beat.mid`).

For each item, note **pass / fail**, plus anything that felt off. Screenshots or short phone videos help a lot.

Before you start, write down your OS, kit model (e.g. Roland TD-07, Alesis Nitro), and how the kit is connected (USB direct or a MIDI interface).

## 1. Setup
- [ ] The app starts. In Settings you can pick your kit as the MIDI input.
- [ ] Hitting each pad during a song makes a mark on the right lane. Note any pad that shows an **"Unmapped pad: MIDI note N"** message, and which pad it was. Hit the head, the rim and the edge of each pad, and the hi-hat open, closed and with the pedal.

## 2. Timing feel (most important)
- [ ] Play along to `beat.mid` as accurately as you can. Do you mostly get **Perfect/Good**? If you're consistently "late" or "early" when you feel on time, adjust the offset with `-`/`+` and note the value that feels right. That tells us your system's latency.
- [ ] Deliberately play early, then late. Does the feedback ("Good · 50ms early", etc.) match?
- [ ] Do the Perfect/Good/OK windows feel too strict, too loose or about right?
- [ ] Slow the song down (Down arrow) to about 0.5x. Does judging still feel fair?

## 3. Scoring
- [ ] Skip notes on purpose. They should show **Miss** and break your combo.
- [ ] Hit random pads between notes. They count as **Extra** and lower accuracy.
- [ ] Hitting pads while paused (Space) should *not* change the score.
- [ ] Rewind (Left arrow or click the progress bar). The on-screen buttons should do everything the keys do. Replayed notes can be scored again, and notes you skipped forward over aren't counted as misses.
- [ ] At the end of the song a summary appears. Do the numbers look believable? **R** or **Enter** restarts, and **Esc** goes back to the menu.

## 4. Practice tools
- [ ] **Pad Setup** (main menu): learn every pad and zone on your kit. Does test mode (`T`) then show each pad on the right lane? Try reordering lanes and merging a lane.
- [ ] **Calibration** (`C` in Pad Setup): hit along with the clicks. Does the offset it sets make timing feel right in a song?
- [ ] **Lessons & Songs**: do the lessons feel well pitched for beginners? Is anything confusing or off?
- [ ] **Count-in**: is there a clear one-bar count before each song, including the 3/4 waltz (3 clicks) and the 12/8 shuffle (4 slower clicks)?
- [ ] **Looping**: set a loop with the on-screen buttons. Does it repeat cleanly and score each pass? Turn on auto speed-up (`A`) at 70% speed. Does it speed up after good passes?
- [ ] **Best scores**: finish a lesson. Is your best shown in the library and the summary?

- [ ] **Guitar Pro files**: open a few real `.gp5` / `.gp` tabs (e.g. from Songsterr) with Open File. Do the drums line up with the music, including after repeats and endings? Any file that fails to open, or sounds wrong?

## 5. General
- [ ] Any crashes, freezes or audio glitches? Note what you were doing.
- [ ] Anything confusing, or missing that you'd expect from apps like Melodics?
