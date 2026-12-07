"""Measure how much sound a recording carries after each loud onset (a shot): the
reverb's tail, as numbers instead of by ear.

Reads WAV files written by the game's test aid NVF_PLAY_TEST_AUDIO_RECORD (32-bit float
stereo; 16-bit PCM is read too). Each file's level is taken in 5 ms windows; an onset is
a window at least JUMP_DB over the quietest of the 200 ms before it and over FLOOR_DB,
at least GAP_S after the last onset. For each onset: its peak (the loudest window of
the first 60 ms), then the mean level of each band after it, in dB under that peak. The
same shots recorded with reverb off and on differ only by the reverb, so the bands'
difference is what the reverb adds. Only onsets within WITHIN_DB of the file's loudest
count (`--within`), so footsteps and room tone between the shots stay out.

    python tools/audio/tails.py off.wav stock.wav baked.wav

Standard library only.
"""

from __future__ import annotations

import argparse
import array
import math
import statistics
import struct
import sys

WINDOW_S = 0.005
JUMP_DB = 15.0
FLOOR_DB = -45.0
GAP_S = 1.2
PEAK_S = 0.06
BANDS = [(0.15, 0.40), (0.40, 0.80), (0.80, 1.50)]
WITHIN_DB = 6.0


def read_wav(path: str) -> tuple[int, int, array.array]:
    """(rate, channels, samples as floats interleaved)."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise ValueError(f"{path}: not a WAV file")
    pos, fmt, samples = 12, None, None
    while pos + 8 <= len(data):
        cid, size = data[pos:pos + 4], struct.unpack_from("<I", data, pos + 4)[0]
        body = data[pos + 8:pos + 8 + size]
        if cid == b"fmt ":
            fmt = struct.unpack_from("<HHIIHH", body)
        elif cid == b"data":
            samples = body
        pos += 8 + size + (size & 1)
    if fmt is None or samples is None:
        raise ValueError(f"{path}: no fmt or data chunk")
    tag, channels, rate, _, _, bits = fmt
    if tag == 3 and bits == 32:
        out = array.array("f")
        out.frombytes(samples[: len(samples) // 4 * 4])
    elif tag == 1 and bits == 16:
        raw = array.array("h")
        raw.frombytes(samples[: len(samples) // 2 * 2])
        out = array.array("f", (x / 32768.0 for x in raw))
    else:
        raise ValueError(f"{path}: format {tag} at {bits} bits not read")
    if sys.byteorder != "little":
        out.byteswap()
    return rate, channels, out


def levels(rate: int, channels: int, s: array.array) -> list[float]:
    """Mean power of each window, in dB full scale (−200 for silence)."""
    n = max(1, int(rate * WINDOW_S)) * channels
    out = []
    for i in range(0, len(s) - n + 1, n):
        chunk = s[i:i + n]
        p = sum(x * x for x in chunk) / n
        out.append(10 * math.log10(p) if p > 1e-20 else -200.0)
    return out


def db_mean(ds: list[float]) -> float:
    p = sum(10 ** (d / 10) for d in ds) / max(1, len(ds))
    return 10 * math.log10(p) if p > 1e-20 else -200.0


def onsets(lv: list[float]) -> list[int]:
    back, gap = int(0.2 / WINDOW_S), int(GAP_S / WINDOW_S)
    found: list[int] = []
    for i in range(back, len(lv)):
        if found and i - found[-1] < gap:
            continue
        if lv[i] > FLOOR_DB and lv[i] - min(lv[i - back:i]) >= JUMP_DB:
            found.append(i)
    return found


def measure(path: str, within: float = WITHIN_DB) -> dict:
    rate, ch, s = read_wav(path)
    lv = levels(rate, ch, s)
    shots = []
    for i in onsets(lv):
        peak = max(lv[i:i + int(PEAK_S / WINDOW_S)])
        bands = []
        for a, b in BANDS:
            w = lv[i + int(a / WINDOW_S):i + int(b / WINDOW_S)]
            bands.append(db_mean(w) - peak if w else float("nan"))
        if all(not math.isnan(x) for x in bands):
            shots.append((i * WINDOW_S, peak, bands))
    if shots:
        loudest = max(sh[1] for sh in shots)
        shots = [sh for sh in shots if sh[1] >= loudest - within]
    return {"path": path, "seconds": len(lv) * WINDOW_S, "shots": shots}


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("wav", nargs="+")
    ap.add_argument("--each", action="store_true", help="list every onset, not only the medians")
    ap.add_argument("--within", type=float, default=WITHIN_DB, help="count onsets within this many dB of the loudest")
    a = ap.parse_args(argv)
    names = [f"{int(x * 1000)}-{int(y * 1000)} ms" for x, y in BANDS]
    first = None
    for path in a.wav:
        m = measure(path, a.within)
        print(f"{path}: {m['seconds']:.1f} s, {len(m['shots'])} onsets")
        if a.each:
            for t, peak, bands in m["shots"]:
                print(f"  at {t:7.2f} s peak {peak:6.1f} dBFS  " + "  ".join(f"{n} {d:6.1f}" for n, d in zip(names, bands)))
        if not m["shots"]:
            continue
        med = [statistics.median(sh[2][k] for sh in m["shots"]) for k in range(len(BANDS))]
        line = "  median dB under the peak: " + ", ".join(f"{n} {d:.1f}" for n, d in zip(names, med))
        if first is None:
            first = med
        else:
            line += "  (vs first: " + ", ".join(f"{d - f:+.1f}" for d, f in zip(med, first)) + ")"
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
