#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fit the component values of src/circuit.rs (the CIRCUIT voice model) to a real TR-909.

usage: python3 -I tools/fit_circuit.py PACK_DIR

PACK_DIR is the folder of a multisampled TR-909 recording pack (one hit per knob setting, the
layout of the free "TR-909 96 kHz 24 bit" pack: BassDrum/, SnareDrum/, LowTom/ ...). The pack is only
measured; nothing from it goes into the program. The envelope fits of the snare and toms read the
tables of src/hw_tables.rs (made by tools/measure_hardware.py from the same pack).

Prints each value with its fit error; copy them into src/circuit.rs. Pure Python, takes a few minutes.
"""
import math
import os
import re
import struct
import sys


def read(p, step=2):
    """Mono float samples of a PCM WAV (every `step`-th sample), and the rate."""
    b = open(p, 'rb').read()
    pos, ch, bits, sr, data = 12, 1, 16, 44100, b''
    while pos + 8 <= len(b):
        cid, n = b[pos:pos + 4], struct.unpack('<I', b[pos + 4:pos + 8])[0]
        if cid == b'fmt ':
            _, ch, sr, _, _, bits = struct.unpack('<HHIIHH', b[pos + 8:pos + 24])
        elif cid == b'data':
            data = b[pos + 8:pos + 8 + n]
        pos += 8 + n + (n & 1)
    w = bits // 8
    fr = w * ch
    out = []
    for i in range(0, len(data) - fr + 1, fr * step):
        s = data[i:i + w]
        v = int.from_bytes(s, 'little', signed=True) if w > 1 else s[0] - 128
        out.append(v / float(1 << (bits - 1)))
    x = out
    pk = max(abs(v) for v in x)
    o = next(i for i, v in enumerate(x) if abs(v) > 0.02 * pk)
    return x[o:], sr / step


def lp(x, sr, fc):
    k = 1 - math.exp(-2 * math.pi * fc / sr)
    y, a = [0.0] * len(x), 0.0
    for i, v in enumerate(x):
        a += k * (v - a)
        y[i] = a
    return y


def pitch_curve(x, sr, fc, tmax):
    y = lp(lp(x, sr, fc), sr, fc)
    ups = [i - 1 + (-y[i - 1]) / (y[i] - y[i - 1]) for i in range(1, min(len(y), int(tmax * sr))) if y[i - 1] < 0 <= y[i]]
    return [((a + b) / 2 / sr, sr / (b - a)) for a, b in zip(ups, ups[1:])]


def env_db(x, sr, step, win, tmax):
    w = int(win * sr)
    out = []
    for k in range(int(tmax / step)):
        seg = x[int(k * step * sr):int(k * step * sr) + w]
        out.append(20 * math.log10(max((abs(v) for v in seg), default=0) + 1e-9))
    return out


def decim(x, sr, fc, factor):
    y = lp(lp(lp(x, sr, fc), sr, fc), sr, fc)
    return y[::factor], sr / factor


def peaks(x, sr, t0, win, fmin, fmax, df, npk):
    a, n = int(t0 * sr), int(win * sr)
    seg = x[a:a + n]
    if len(seg) < n:
        return []
    seg = [v * (0.5 - 0.5 * math.cos(2 * math.pi * i / (n - 1))) for i, v in enumerate(seg)]
    fs, f = [], fmin
    while f <= fmax:
        w = 2 * math.pi * f / sr
        c = sum(v * math.cos(w * i) for i, v in enumerate(seg))
        s = sum(v * math.sin(w * i) for i, v in enumerate(seg))
        fs.append((f, c * c + s * s))
        f += df
    pk = []
    for i in range(1, len(fs) - 1):
        if fs[i][1] > fs[i - 1][1] and fs[i][1] >= fs[i + 1][1]:
            a0, b0, c0 = fs[i - 1][1], fs[i][1], fs[i + 1][1]
            d = 0.5 * (a0 - c0) / (a0 - 2 * b0 + c0) if a0 - 2 * b0 + c0 else 0
            pk.append((b0, fs[i][0] + d * df))
    pk.sort(reverse=True)
    m = pk[0][0] if pk else 1
    return [(f, 10 * math.log10(p / m)) for p, f in pk[:npk]]


def nm(f, x0, it=3000):
    """Nelder-Mead."""
    n = len(x0)
    pts = [list(x0)] + [[x0[j] + ((abs(x0[j]) * 0.2 + 0.01) if j == i else 0) for j in range(n)] for i in range(n)]
    vals = [f(p) for p in pts]
    for _ in range(it):
        o = sorted(range(n + 1), key=lambda i: vals[i])
        pts, vals = [pts[i] for i in o], [vals[i] for i in o]
        if abs(vals[-1] - vals[0]) < 1e-10:
            break
        c = [sum(p[j] for p in pts[:-1]) / n for j in range(n)]
        xr = [c[j] + (c[j] - pts[-1][j]) for j in range(n)]
        fr = f(xr)
        if fr < vals[0]:
            xe = [c[j] + 2 * (c[j] - pts[-1][j]) for j in range(n)]
            fe = f(xe)
            pts[-1], vals[-1] = (xe, fe) if fe < fr else (xr, fr)
        elif fr < vals[-2]:
            pts[-1], vals[-1] = xr, fr
        else:
            xc = [c[j] + 0.5 * (pts[-1][j] - c[j]) for j in range(n)]
            fc = f(xc)
            if fc < vals[-1]:
                pts[-1], vals[-1] = xc, fc
            else:
                for i in range(1, n + 1):
                    pts[i] = [pts[0][j] + 0.5 * (pts[i][j] - pts[0][j]) for j in range(n)]
                    vals[i] = f(pts[i])
    return pts[0], vals[0]


def best_of(f, starts, rounds=3):
    res = []
    for s in starts:
        x, v = nm(f, s)
        for _ in range(rounds):
            x, v = nm(f, x)
        res.append((x, v))
    return min(res, key=lambda z: z[1])


def sp(x):
    return x + math.log1p(math.exp(-x)) if x > 0 else math.log1p(math.exp(x))


pack = sys.argv[1]
here = os.path.dirname(os.path.abspath(__file__))
P = lambda f: read(os.path.join(pack, f))
r4 = lambda v: [round(a, 4) for a in v]

# --- bass drum pitch: f = F0 + SWEEP * e^(-t/PTAU), fitted in cents to the zero-crossing pitch
print("BD pitch (F0, SWEEP, PTAU) for TUNE 0, 25 .. 100 %")
for tu in (0, 25, 50, 75, 100):
    x, sr = P(f"BassDrum/BassDrum909-tune{tu:03d}-attack000-decay100.wav")
    pts = [(t, f) for t, f in pitch_curve(x, sr, 900, 0.35) if t > 0.002]
    m = lambda p, t: p[0] + p[1] * math.exp(-t / p[2])
    err = lambda p: 1e9 if p[1] < 0 or p[2] < 5e-4 else sum((1200 * math.log2(max(m(p, t), 1) / v)) ** 2 for t, v in pts) / len(pts)
    p, e = best_of(err, ([49, 250, 0.008], [49, 200, 0.02]))
    print(f"  {tu:3d} %  {r4(p)}  error {e ** .5:.1f} cents")

# --- bass drum VCA: the capacitor drained by a constant current in DRAIN s, transistor knee KNEE
print("BD envelope (DRAIN, KNEE) for DECAY 0, 25 .. 100 %")
for d in (0, 25, 50, 75, 100):
    x, sr = P(f"BassDrum/BassDrum909-tune050-attack000-decay{d:03d}.wav")
    e = env_db(x, sr, 0.005, 0.022, 1.2)
    top = max(e[:6])
    ts = []
    for i, v in enumerate(e):
        if v - top < -38:  # stop above the recording's noise floor
            break
        ts.append((i * 0.005, v - top))
    m = lambda p, t: 20 * math.log10(max(p[1] * sp((1 - t / p[0]) / p[1]) / (p[1] * sp(1 / p[1])), 1e-12))
    err = lambda p: 1e9 if min(p) <= 0.002 else sum((m(p, t) - v) ** 2 for t, v in ts) / len(ts)
    p, er = best_of(err, [[a, b] for a in (0.08, 0.15, 0.3) for b in (0.1, 0.3, 0.6)], 2)
    print(f"  {d:3d} %  {r4(p)}  error {er ** .5:.2f} dB")

# --- snare: the bend of the first 15 ms from the spectrum (falls with a 5 ms time constant)
print("SD bend (Hz) for TUNE 0, 50, 100 % (5 ms time constant)")
for tu in (0, 50, 100):
    x, sr = decim(*P(f"SnareDrum/SnareDrum909-tune{tu:03d}-tone000-snappy000.wav"), 2000, 6)
    f0 = peaks(x, sr, 0.0, 0.015, 80, 700, 4, 1)[0][0]
    base = peaks(x, sr, 0.02, 0.04, 80, 700, 2, 1)[0][0]
    tau = 0.005
    print(f"  {tu:3d} %  base {base:.1f} Hz  bend {(f0 - base) * 0.015 / (tau * (1 - math.exp(-0.015 / tau))):.0f} Hz")

# --- toms: f = F(TUNE) * (1 + a e^(-t/t1) + b e^(-t/t2)), shared by every TUNE; the second
# oscillator's ratio and level
print("toms: sweep (a, t1, b, t2), F for TUNE 0, 10 .. 100 %, second oscillator")
T0, W = [0.0, 0.01, 0.02, 0.035, 0.05, 0.075, 0.1, 0.15, 0.2, 0.3, 0.4], 0.08
shape = lambda p, t0: sum(1 + p[0] * math.exp(-(t0 + W * i / 30) / p[1]) + p[2] * math.exp(-(t0 + W * i / 30) / p[3]) for i in range(30)) / 30
for name, lo, hi in (("LowTom", 60, 132), ("MidTom", 87, 159), ("HiTom", 101, 187)):
    trs, subs = {}, []
    for tu in range(0, 101, 10):
        x, sr = decim(*P(f"{name}/{name}909-tune{tu:03d}-decay100.wav"), 1500, 8)
        g, tr = lo + (hi - lo) * tu / 100, []
        for t0 in T0:
            pk = peaks(x, sr, t0, W, g * 0.75, g * 1.4, 0.5, 1)
            if pk:
                tr.append((t0, pk[0][0]))
                g = pk[0][0]
        trs[tu] = tr
        if tu == 50:
            for t0 in (0.0, 0.3):
                pk = peaks(x, sr, t0, 0.1, 30, 700, 0.5, 6)
                sub = next((q for q in pk[1:] if 0.55 < q[0] / pk[0][0] < 0.8), None)
                if sub:
                    subs.append((t0, round(sub[0] / pk[0][0], 3), round(sub[1], 1)))

    def err(p):
        if p[1] < 0.001 or p[3] < p[1] or p[0] < 0 or p[2] < 0:
            return 1e9
        tot = n = 0
        for tu in (k for k in trs if k >= 30):
            F = sum(v / shape(p, t) for t, v in trs[tu]) / len(trs[tu])
            for t, v in trs[tu]:
                tot += (1200 * math.log2(F * shape(p, t) / v)) ** 2
                n += 1
        return tot / n
    p, e = best_of(err, ([0.1, 0.01, 0.05, 0.2], [0.2, 0.005, 0.08, 0.1]), 2)
    F = [round(sum(v / shape(p, t) for t, v in trs[tu]) / len(trs[tu]), 2) for tu in range(0, 101, 10)]
    print(f"  {name}: {r4(p)}  error {e ** .5:.1f} cents\n    F {F}\n    second oscillator (time, ratio, dB) {subs}")

# --- VCAs of the snare and toms: e^(-t/tau) above a threshold, soft knee, from hw_tables.rs
T = open(os.path.join(here, "..", "src", "hw_tables.rs")).read()


def tab(name):
    m = re.search(r"pub const %s: \[\[f32; (\d+)\]; (\d+)\] = \[(.*?)\n\];" % name, T, re.S)
    return [[float(v) for v in r.split(",") if v.strip()] for r in re.findall(r"\[([^\[\]]*)\]", m.group(3))]


def vca_db(p, knee, t):
    tau, th = p
    g0 = knee * sp((1 - th) / knee)
    return 20 * math.log10(max(knee * sp((math.exp(-t / tau) - th) / knee) / g0, 1e-12))


print("VCAs (tau, threshold) per knob row; knee fixed per voice")
for name, knee in (("SD_TONE_ENV", 0.00173), ("SD_NOISE_ENV", 0.01533), ("LOWTOM_ENV", 0.00444), ("MIDTOM_ENV", 0.00304), ("HITOM_ENV", 0.00272)):
    out = []
    for r in tab(name):
        ts = [(i * 0.005, v) for i, v in enumerate(r) if v > -60][::2]
        err = lambda p: 1e9 if p[0] <= 0 or p[1] < 0 or p[1] > 0.6 else sum((vca_db(p, knee, t) - v) ** 2 for t, v in ts) / len(ts)
        p, e = min((nm(err, [a, b], 300) for a in (0.05, 0.2, 0.8) for b in (0.05, 0.2, 0.4)), key=lambda z: z[1])
        out.append((round(p[0], 4), round(p[1], 4), round(e ** .5, 2)))
    print(f"  {name} (knee {knee}): {out}")
