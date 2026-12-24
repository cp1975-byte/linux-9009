"""Measures real TR-909 recordings and writes src/hw_tables.rs: pitch and envelope curves of the
bass drum, toms and snare, as functions of their knobs. These are measurements (Hz and dB over time);
no audio from the recordings goes into the program.

usage: python3 -I tools/measure_hardware.py PACK_DIR OUT.rs HAT_SET_DIR
PACK_DIR: the "TR-909-96kHz-24bit" folder of the audiorealism.se TR-909 sample pack (one 909, recorded
from its individual outputs at 96 kHz; knobs at 0/25/50/75/100 % or 0..100 % in steps of 10 %).
HAT_SET_DIR: a hi-hat set with six DECAY positions (HHCD0..HHCDA, HHOD0..HHODA): the open hat's DECAY
curves and the envelopes used when you supply your own hat recordings (see src/samples.rs).
Neither recording set is part of this project.
"""
import math, os, struct, sys

pack, out, hat_set = sys.argv[1], sys.argv[2], sys.argv[3]
STEP = 0.005          # table time step (s)
NP = 81               # pitch curves: 0 .. 0.4 s
NE = 301              # envelopes: 0 .. 1.5 s
KN = (0, 25, 50, 75, 100)


def read(p, step=2):
    b = open(p, 'rb').read(); pos = 12; ch = 1; bits = 16; sr = 44100; fmt = 1; data = b''
    while pos + 8 <= len(b):
        cid = b[pos:pos + 4]; ln = struct.unpack('<I', b[pos + 4:pos + 8])[0]; body = b[pos + 8:pos + 8 + ln]
        if cid == b'fmt ':
            fmt, ch, sr = struct.unpack('<HHI', body[0:8]); bits = struct.unpack('<H', body[14:16])[0]
            if fmt == 0xFFFE:
                fmt = struct.unpack('<H', body[24:26])[0]
        elif cid == b'data':
            data = body; break
        pos += 8 + ln + (ln & 1)
    bp = bits // 8; n = len(data) // (bp * ch); x = []
    for i in range(0, n, step):
        o = i * bp * ch
        if fmt == 3:
            v = struct.unpack_from('<f', data, o)[0]
        elif bits == 24:
            v = int.from_bytes(data[o:o + 3], 'little', signed=True) / 8388608
        else:
            v = struct.unpack_from('<h', data, o)[0] / 32768
        x.append(v)
    sr //= step
    pk = max(abs(v) for v in x)
    o = next(i for i, v in enumerate(x) if abs(v) > 0.02 * pk)
    return x[o:], sr


def lp(x, sr, fc):
    k = 1 - math.exp(-2 * math.pi * fc / sr); y = [0.0] * len(x); a = 0.0
    for i, v in enumerate(x):
        a += k * (v - a); y[i] = a
    return y


def hp(x, sr, fc):
    l = lp(x, sr, fc); return [a - b for a, b in zip(x, l)]


def envelope(x, sr, win=0.012):
    """dB relative to the loudest point; the tail below the noise floor is extrapolated."""
    w = int(win * sr); e = []
    for k in range(NE):
        a = int(k * STEP * sr); seg = x[a:a + w]
        m = max((abs(v) for v in seg), default=0.0)
        e.append(20 * math.log10(m + 1e-12))
    top = max(e); e = [v - top for v in e]
    im = e.index(0.0)
    cut = next((i for i in range(im, NE) if e[i] < -42), None)
    if cut is not None:
        j = next((i for i in range(im, cut) if e[i] < -27), max(im, cut - 4))
        slope = (e[cut] - e[j]) / max(cut - j, 1)
        slope = min(slope, -0.05)
        for i in range(cut, NE):
            e[i] = max(e[cut] + slope * (i - cut), -120.0)
    return [round(v, 2) for v in e]


def monotone(c):
    """pitch never rises again (the measured wobble comes from the analysis window)"""
    for i in range(1, len(c)):
        c[i] = min(c[i], c[i - 1])
    return c


def pitch_zero_cross(x, sr, fc):
    y = lp(lp(x, sr, fc), sr, fc); ups = []
    for i in range(1, min(len(y), int(0.45 * sr))):
        if y[i - 1] < 0 <= y[i]:
            ups.append(i - 1 + (-y[i - 1]) / (y[i] - y[i - 1]))
    pts = [((a + b) / 2 / sr, sr / (b - a)) for a, b in zip(ups, ups[1:])]
    c = []
    for k in range(NP):
        t = k * STEP
        if t <= pts[0][0]:
            # before the first full period: continue the first slope back to t = 0
            (t0, f0), (t1, f1) = pts[0], pts[1]
            c.append(f0 + (f0 - f1) * (t0 - t) / max(t1 - t0, 1e-4))
            continue
        for (ta, fa), (tb, fb) in zip(pts, pts[1:]):
            if ta <= t <= tb:
                c.append(fa + (fb - fa) * (t - ta) / (tb - ta)); break
        else:
            c.append(pts[-1][1])
    return monotone(c)


def peak_freq(x, sr, t0, win, fmin, fmax):
    a = int(t0 * sr); n = int(win * sr); seg = x[a:a + n]
    if len(seg) < n:
        return None
    seg = [v * (0.5 - 0.5 * math.cos(2 * math.pi * i / (n - 1))) for i, v in enumerate(seg)]
    best = (0, fmin); f = fmin; spec = []
    while f <= fmax:
        w = 2 * math.pi * f / sr; c = s = 0.0
        for i, v in enumerate(seg):
            c += v * math.cos(w * i); s += v * math.sin(w * i)
        spec.append((f, c * c + s * s)); f += 1.0
    i = max(range(1, len(spec) - 1), key=lambda k: spec[k][1])
    a0, b0, c0 = spec[i - 1][1], spec[i][1], spec[i + 1][1]
    d = 0.5 * (a0 - c0) / (a0 - 2 * b0 + c0) if (a0 - 2 * b0 + c0) else 0.0
    return spec[i][0] + d


def pitch_spectral(x, sr, fmin, fmax, win=0.03):
    d = lp(lp(lp(x, sr, 1200), sr, 1200), sr, 1200)[::8]; dsr = sr / 8
    pts = []
    t = 0.0
    while t < 0.42:
        f = peak_freq(d, dsr, t, win, fmin, fmax)
        if f is None:
            break
        pts.append((t + win / 2, f)); t += 0.01
    c = []
    for k in range(NP):
        tt = k * STEP
        if tt <= pts[0][0]:
            c.append(pts[0][1]); continue
        for (ta, fa), (tb, fb) in zip(pts, pts[1:]):
            if ta <= tt <= tb:
                c.append(fa + (fb - fa) * (tt - ta) / (tb - ta)); break
        else:
            c.append(pts[-1][1])
    return monotone(c)


def f(path):
    return os.path.join(pack, path)


def table(name, rows):
    inner = ",\n    ".join("[" + ", ".join(f"{v:.2f}" for v in r) + "]" for r in rows)
    return f"pub const {name}: [[f32; {len(rows[0])}]; {len(rows)}] = [\n    {inner},\n];\n"


src = ["// Generated by tools/measure_hardware.py from recordings of a real TR-909 (see that script).",
       "// Pitch tables in Hz and envelopes in dB (0 = loudest), every 5 ms, for knob positions 0, 25, 50,",
       "// 75 and 100 % (toms: every 10 %). Measurements only: no audio from the recordings is in the program.", "",
       f"pub const STEP: f32 = {STEP};", ""]

print("bass drum", file=sys.stderr)
src.append(table("BD_PITCH", [pitch_zero_cross(*read(f(f"BassDrum/BassDrum909-tune{k:03d}-attack000-decay100.wav")), 600) for k in KN]))
src.append(table("BD_ENV", [envelope(*read(f(f"BassDrum/BassDrum909-tune050-attack000-decay{k:03d}.wav"))) for k in KN]))

for tom, lo, hi in (("LowTom", 50, 220), ("MidTom", 60, 280), ("HiTom", 80, 340)):
    print(tom, file=sys.stderr)
    # the toms were recorded every 10 %: 11 rows
    src.append(table(tom.upper() + "_PITCH", [pitch_spectral(*read(f(f"{tom}/{tom}909-tune{k:03d}-decay100.wav")), lo, hi) for k in range(0, 101, 10)]))
    src.append(table(tom.upper() + "_ENV", [envelope(*read(f(f"{tom}/{tom}909-tune050-decay{k:03d}.wav"))) for k in range(0, 101, 10)]))

print("snare", file=sys.stderr)
src.append(table("SD_PITCH", [pitch_spectral(*read(f(f"SnareDrum/SnareDrum909-tune{k:03d}-tone000-snappy000.wav")), 90, 300) for k in KN]))
src.append(table("SD_TONE_ENV", [envelope(*read(f(f"SnareDrum/SnareDrum909-tune{k:03d}-tone000-snappy000.wav"))) for k in KN]))
noise = []
for k in KN:
    x, sr = read(f(f"SnareDrum/SnareDrum909-tune050-tone{k:03d}-snappy100.wav"))
    noise.append(envelope(hp(hp(x, sr, 1500), sr, 1500), sr))
src.append(table("SD_NOISE_ENV", noise))
# snappy: level of the noise (above 1.5 kHz) against the drum tone, in dB
lv = []
for k in KN:
    x, sr = read(f(f"SnareDrum/SnareDrum909-tune050-tone050-snappy{k:03d}.wav"))
    h = hp(hp(x, sr, 1500), sr, 1500)
    lv.append(20 * math.log10(max(abs(v) for v in h[:int(0.06 * sr)]) / max(abs(v) for v in x[:int(0.06 * sr)]) + 1e-9))
src.append("/// snare: noise peak (above 1.5 kHz) against the whole sound, dB, for SNAPPY 0..100 %\n"
           "pub const SD_SNAPPY_DB: [f32; 5] = [" + ", ".join(f"{v:.2f}" for v in lv) + "];\n")
# hi-hats: the decay envelopes of real ones (closed: every DECAY position of the measured unit; open: six
# DECAY positions of Rob Roy's unit), and the envelopes of the samples each hat is played from
NH = 104  # 0 .. 0.515 s


def hat_env(x, sr):
    w = int(0.006 * sr); e = []
    for k in range(NH):
        a = int(k * STEP * sr); seg = x[a:a + w]
        m = max((abs(v) for v in seg), default=0.0)
        e.append(20 * math.log10(m + 1e-12))
    top = max(e[:4]); e = [max(v - top, -90.0) for v in e]
    # below the recording's noise floor: keep falling at the last slope
    cut = next((i for i in range(len(e)) if e[i] < -55), None)
    if cut is not None and cut > 3:
        slope = min((e[cut] - e[cut - 3]) / 3, -0.5)
        for i in range(cut, NH):
            e[i] = max(e[cut] + slope * (i - cut), -90.0)
    return [round(v, 2) for v in e]


print("hi-hats", file=sys.stderr)
src.append("/// closed hi-hat envelope (dB) for DECAY 0, 25, 50, 75, 100 %, every 5 ms to 0.515 s")
src.append(table("CH_ENV", [hat_env(*read(f(f"ClosedHat/ClosedHat909-decay{k:03d}.wav"))) for k in KN]))
here = os.path.dirname(os.path.abspath(__file__))
rr = lambda n: read(os.path.join(hat_set, n + ".WAV"), 1)
# the open hat's DECAY knob, measured at six positions on Rob Roy's 909 (HHOD0 .. HHODA)
src.append("/// open hi-hat envelope (dB) for DECAY 0, 20, 40, 60, 80, 100 % (HHOD0..HHODA of the hat set)")
src.append(table("OH_ENV", [hat_env(*rr(f"HHOD{k}")) for k in "02468A"]))
src.append("/// envelope of the sample the open hat is played from (HHODA.WAV)")
src.append(table("HAT_SRC_ENV", [hat_env(*rr("HHODA"))]))
src.append("/// envelope of the sample the closed hat is played from (HHCDA.WAV)")
src.append(table("HAT_CH_SRC_ENV", [hat_env(*rr("HHCDA"))]))
open(out, 'w').write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n" + "\n".join(src))
print("written", out, file=sys.stderr)
