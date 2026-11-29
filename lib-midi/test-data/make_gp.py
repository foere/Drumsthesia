"""Generates Guitar Pro test fixtures for lib-midi's importer tests.

Requires PyGuitarPro (pip install pyguitarpro). Usage:
    python3 make_gp.py            # writes repeats.gp5/.gp4/.gp3 next to this script

repeats.gp5, 4/4 at 120 bpm:
  Drums (percussion, channel 10):
    bar 1  |: 8th hi-hats, kick on 1 & 3, snare on 2 & 4
    bar 2     1st ending: same groove, repeat once :|
    bar 3     2nd ending: four quarter-note crashes
    bar 4     tempo -> 90, time signature 3/4: kick, snare, snare (quarters)
    bar 5     4/4, eighth-note triplet hi-hats (12 per bar)
  Guitar (standard tuning): one quarter note per bar, open low E (MIDI 40),
    then 5th fret on the A string (MIDI 50) in bar 3.
Played order: 1 2 1 3 4 5 (6 bars).
"""
import os

import guitarpro as gp

HH, KICK, SNARE, CRASH = 42, 36, 38, 49


def beat(voice, dur, notes, tuplet=None):
    b = gp.Beat(voice)
    b.duration = gp.Duration(value=dur)
    if tuplet:
        b.duration.tuplet = gp.Tuplet(enters=3, times=2)
    b.status = gp.BeatStatus.normal if notes else gp.BeatStatus.rest
    for value, string in notes:
        n = gp.Note(b)
        n.value = value
        n.string = string
        n.type = gp.NoteType.normal
        n.velocity = 95
        b.notes.append(n)
    voice.beats.append(b)
    return b


def groove(voice):
    for i in range(8):
        notes = [(HH, 1)]
        if i in (0, 4):
            notes.append((KICK, 2))
        if i in (2, 6):
            notes.append((SNARE, 3))
        beat(voice, 8, notes)


def main():
    song = gp.Song()
    song.title = "Repeats test"
    song.tempo = 120

    drums = song.tracks[0]
    drums.name = "Drums"
    drums.isPercussionTrack = True
    drums.channel.channel = 9
    drums.channel.effectChannel = 9
    drums.strings = [gp.GuitarString(n, 0) for n in range(1, 7)]

    guitar = gp.Track(song)
    guitar.name = "Guitar"
    guitar.number = 2
    guitar.channel.channel = 0
    guitar.channel.effectChannel = 1
    guitar.channel.instrument = 29
    guitar.strings = [gp.GuitarString(i + 1, v) for i, v in enumerate([64, 59, 55, 50, 45, 40])]
    song.tracks.append(guitar)

    # Song starts with one measure; add four more.
    for _ in range(4):
        song.newMeasure()
    h = song.measureHeaders
    h[0].isRepeatOpen = True
    h[1].repeatAlternative = 1      # 1st ending
    h[1].repeatClose = 1            # repeat once
    h[2].repeatAlternative = 2      # 2nd ending
    h[3].timeSignature = gp.TimeSignature(numerator=3, denominator=gp.Duration(value=4))

    d = [m.voices[0] for m in drums.measures]
    groove(d[0])
    groove(d[1])
    for _ in range(4):
        beat(d[2], 4, [(CRASH, 1)])
    b = beat(d[3], 4, [(KICK, 2)])
    b.effect.mixTableChange = gp.MixTableChange(tempo=gp.MixTableItem(value=90))
    beat(d[3], 4, [(SNARE, 3)])
    beat(d[3], 4, [(SNARE, 3)])
    for _ in range(12):
        beat(d[4], 8, [(HH, 1)], tuplet=True)

    g = [m.voices[0] for m in guitar.measures]
    for i, v in enumerate(g):
        bars = 3 if i == 3 else 4
        beat(v, 4, [(5, 5)] if i == 2 else [(0, 6)])
        for _ in range(bars - 1):
            beat(v, 4, [])

    here = os.path.dirname(os.path.abspath(__file__))
    for ext in ("gp5", "gp4", "gp3"):
        gp.write(song, os.path.join(here, "repeats." + ext))
        print("wrote repeats." + ext)


if __name__ == "__main__":
    main()
