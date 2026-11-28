#!/usr/bin/env python3
"""Generates the bundled starter lessons as MIDI files.

All patterns are original, written for Drumsthesia; no external material.
Run: python3 lessons/generate.py   (writes lessons/*.mid)

Each lesson: drums on channel 10 (GM), plus a simple bass line on channel 1
so the grooves feel musical. Tempo, time signature and track names are set
so the app's grid, count-in and tempo display work.
"""
import os
import re
import struct

TPQ = 480
KICK, SNARE, XSTICK, HH, HH_OPEN, HH_PEDAL = 36, 38, 37, 42, 46, 44
CRASH, RIDE, TOM_HI, TOM_MID, TOM_LO = 49, 51, 48, 45, 41


def vlq(n):
    out = [n & 0x7F]
    n >>= 7
    while n:
        out.insert(0, (n & 0x7F) | 0x80)
        n >>= 7
    return bytes(out)


def track(events):
    """events: list of (abs_tick, bytes). Sorted, delta-encoded, end-of-track added."""
    events = sorted(events, key=lambda e: (e[0], e[1][0] & 0xF0 != 0x80))
    data, now = b"", 0
    for t, e in events:
        data += vlq(t - now) + e
        now = t
    data += b"\x00\xff\x2f\x00"
    return b"MTrk" + struct.pack(">I", len(data)) + data


def meta_name(name):
    b = name.encode()
    return b"\xff\x03" + vlq(len(b)) + b


def write(path, title, bpm, sig, drum_notes, bass_notes=()):
    num, den = sig
    den_pow = den.bit_length() - 1
    tempo = round(60_000_000 / bpm)
    meta = [
        (0, meta_name(title)),
        (0, b"\xff\x51\x03" + tempo.to_bytes(3, "big")),
        (0, bytes([0xFF, 0x58, 0x04, num, den_pow, 24, 8])),
    ]
    drums = [(0, meta_name("Drums"))]
    for t, n, v in drum_notes:
        drums.append((t, bytes([0x99, n, v])))
        drums.append((t + TPQ // 8, bytes([0x89, n, 0])))
    bass = [(0, meta_name("Bass")), (0, bytes([0xC0, 33]))]  # fingered bass
    for t, n, length in bass_notes:
        bass.append((t, bytes([0x90, n, 90])))
        bass.append((t + length, bytes([0x80, n, 0])))
    hdr = b"MThd" + struct.pack(">IHHH", 6, 1, 3, TPQ)
    with open(path, "wb") as f:
        f.write(hdr + track(meta) + track(drums) + track(bass))


def bars(n, beats_per_bar, pattern):
    """pattern(bar, beat_ticks) -> list of (tick_in_bar, note, vel)."""
    out = []
    bar_len = TPQ * beats_per_bar
    for b in range(n):
        out += [(b * bar_len + t, note, v) for t, note, v in pattern(b, bar_len)]
    return out


def bassline(n, beats_per_bar, roots, step=TPQ):
    out = []
    bar_len = TPQ * beats_per_bar
    for b in range(n):
        root = roots[b % len(roots)]
        for t in range(0, bar_len, step):
            out.append((b * bar_len + t, root, step - 20))
    return out


E, A, D, G, C = 40, 45, 38, 43, 36
ROOTS = [E, E, A, A, D, D, A, A]
Q, E8, S16 = TPQ, TPQ // 2, TPQ // 4


def every(step, length, note, vel=90, start=0):
    return [(t, note, vel) for t in range(start, length, step)]


LESSONS = []


def lesson(fn):
    LESSONS.append(fn)
    return fn


@lesson
def l01():
    def p(b, L):
        return every(Q, L, HH, 80) + [(0, KICK, 110), (2 * Q, KICK, 110), (Q, SNARE, 110), (3 * Q, SNARE, 110)]
    return "01 Quarter-note rock beat", 70, (4, 4), bars(8, 4, p), bassline(8, 4, ROOTS)


@lesson
def l02():
    def p(b, L):
        return every(E8, L, HH, 80) + [(0, KICK, 110), (2 * Q, KICK, 110), (Q, SNARE, 110), (3 * Q, SNARE, 110)]
    return "02 Eighth-note rock beat", 85, (4, 4), bars(8, 4, p), bassline(8, 4, ROOTS, E8)


@lesson
def l03():
    def p(b, L):
        hats = [(t, HH, 100 if t % Q == 0 else 60) for t in range(0, L, E8)]
        kick = [(0, KICK, 110), (2 * Q, KICK, 110), (2 * Q + E8, KICK, 100)]
        crash = [(0, CRASH, 110)] if b % 4 == 0 else []
        if crash:
            hats = hats[1:]
        return hats + kick + crash + [(Q, SNARE, 110), (3 * Q, SNARE, 110)]
    return "03 Rock beat with crashes and accents", 90, (4, 4), bars(8, 4, p), bassline(8, 4, ROOTS, E8)


@lesson
def l04():
    def p(b, L):
        hats = [(t, HH, 90 if t % E8 == 0 else 55) for t in range(0, L, S16)]
        return hats + [(0, KICK, 110), (Q + 3 * S16, KICK, 95), (2 * Q + E8, KICK, 105), (Q, SNARE, 110), (3 * Q, SNARE, 110)]
    return "04 Sixteenth-note hi-hat groove", 75, (4, 4), bars(8, 4, p), bassline(8, 4, ROOTS, E8)


@lesson
def l05():
    def p(b, L):
        offbeat_open = [(t + E8, HH_OPEN, 90) for t in range(0, L, Q)]
        closed = every(Q, L, HH, 70)
        return every(Q, L, KICK, 115) + closed + offbeat_open + [(Q, SNARE, 105), (3 * Q, SNARE, 105)]
    return "05 Four on the floor (disco)", 110, (4, 4), bars(8, 4, p), bassline(8, 4, [A, A, D, E], E8)


@lesson
def l06():
    def p(b, L):
        if b % 4 == 3:  # fill bar
            fill = [(i * S16, [SNARE, SNARE, SNARE, SNARE, TOM_HI, TOM_HI, TOM_HI, TOM_HI,
                               TOM_MID, TOM_MID, TOM_MID, TOM_MID, TOM_LO, TOM_LO, TOM_LO, TOM_LO][i], 100)
                    for i in range(16)]
            return fill + [(0, KICK, 110)]
        crash = [(0, CRASH, 110)] if b % 4 == 0 and b > 0 else []
        hats = every(E8, L, HH, 80, start=E8 if crash else 0)
        return crash + hats + [(0, KICK, 110), (2 * Q, KICK, 110), (Q, SNARE, 110), (3 * Q, SNARE, 110)]
    return "06 Groove with a tom fill every 4 bars", 85, (4, 4), bars(8, 4, p) + [(8 * 4 * Q, CRASH, 110), (8 * 4 * Q, KICK, 110)], bassline(8, 4, ROOTS, E8)


@lesson
def l07():
    def p(b, L):
        return [(t, SNARE, 100 if t % Q == 0 else 70) for t in range(0, L, S16)] + every(Q, L, HH_PEDAL, 70)
    return "07 Rudiment: single strokes on the snare", 70, (4, 4), bars(8, 4, p)


@lesson
def l08():
    def p(b, L):
        # Accents move around: 1, e, &, a of each beat across the bars.
        accent = (b % 4) * S16
        return [(t, SNARE, 115 if t % Q == accent else 45) for t in range(0, L, S16)] + every(Q, L, KICK, 90)
    return "08 Rudiment: moving sixteenth-note accents", 65, (4, 4), bars(8, 4, p)


@lesson
def l09():
    T = TPQ // 2  # one eighth note; 12 per bar of 12/8

    def p(b, L):
        rides = [(t, RIDE, 100 if t % (3 * T) == 0 else 70) for t in range(0, L, T)]
        backbeat = [(3 * T, SNARE, 110), (9 * T, SNARE, 110), (3 * T, HH_PEDAL, 70), (9 * T, HH_PEDAL, 70)]
        return rides + [(0, KICK, 110), (6 * T, KICK, 105)] + backbeat
    out = []
    bar_len = 12 * T
    for b in range(8):
        out += [(b * bar_len + t, n, v) for t, n, v in p(b, bar_len)]
    bass = []
    for b in range(8):
        root = [E, E, A, E, A, A, E, E][b]
        for beat in range(4):
            bass.append((b * bar_len + beat * 3 * T, root, 2 * T))
            bass.append((b * bar_len + beat * 3 * T + 2 * T, root + 12, T - 10))
    # Quarter-note tempo 90 = dotted quarter 60.
    return "09 12-8 blues shuffle", 90, (12, 8), out, bass


@lesson
def l10():
    def p(b, L):
        return [(0, KICK, 110), (Q, HH, 80), (2 * Q, HH, 80), (Q, SNARE, 90) if b % 2 else (2 * Q, SNARE, 90)]
    return "10 Waltz in 3-4", 100, (3, 4), bars(8, 3, p), bassline(8, 3, [C, G, C, G, A, D, G, C])


@lesson
def l11():
    def p(b, L):
        return (every(E8, L, HH, 75) + [(0, KICK, 110), (Q + E8, KICK, 100), (2 * Q + E8, KICK, 100)]
                + [(Q, XSTICK, 100), (3 * Q, XSTICK, 100)])
    return "11 Cross-stick groove", 95, (4, 4), bars(8, 4, p), bassline(8, 4, [A, A, D, E], E8)


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    for fn in LESSONS:
        title, bpm, sig, drums, *bass = fn()
        safe = re.sub(r"[^A-Za-z0-9-]+", "_", title).strip("_")
        path = os.path.join(here, safe + ".mid")
        write(path, title, bpm, sig, drums, bass[0] if bass else ())
        print("wrote", os.path.basename(path))
