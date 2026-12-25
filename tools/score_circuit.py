#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""How close the CIRCUIT voice model is to a real TR-909.

usage: python3 -I tools/score_circuit.py PACK_DIR BINARY OUT_DIR [VOICES]

PACK_DIR is the free "TR-909 96 kHz 24 bit" multisampled pack (BassDrum/, SnareDrum/, LowTom/ ...),
BINARY the linux9009 program (its --render-voice option renders each hit), OUT_DIR a folder for the
renders. VOICES is a comma list (BD,SD,LT,MT,HT,RS,CP; ACCBD … ACCCP add the accent checks).
The pack is only measured; nothing from it goes into the program.

For every hit: the level envelope (dB, against its own peak, down to -40 dB), the spectrum of the
first 85 ms (third-octave bands) and, for the bass drum and toms, the pitch over time (cents), each
as the mean difference from the recording; and the level against the recording.
"""
import cmath, math, os, struct, subprocess, sys

PACK, BIN, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
ONLY = sys.argv[4].split(',') if len(sys.argv) > 4 else None
os.makedirs(OUT, exist_ok=True)


def read(p):
    b = open(p, 'rb').read()
    pos, ch, bits, sr, data, fmt = 12, 1, 16, 44100, b'', 1
    while pos + 8 <= len(b):
        cid, n = b[pos:pos + 4], struct.unpack('<I', b[pos + 4:pos + 8])[0]
        if cid == b'fmt ':
            fmt, ch, sr, _, _, bits = struct.unpack('<HHIIHH', b[pos + 8:pos + 24])
        elif cid == b'data':
            data = b[pos + 8:pos + 8 + n]
        pos += 8 + n + (n & 1)
    w = bits // 8
    fr = w * ch
    step = 2 if sr > 60000 else 1
    out = []
    for i in range(0, len(data) - fr + 1, fr * step):
        s = data[i:i + w]
        if fmt == 3:
            v = struct.unpack('<f', s)[0]
        else:
            v = int.from_bytes(s, 'little', signed=True) / float(1 << (bits - 1))
        out.append(v)
    sr = sr / step
    pk = max(abs(v) for v in out) or 1
    o = next(i for i, v in enumerate(out) if abs(v) > 0.05 * pk)
    o = max(0, o - int(0.0005 * sr))
    return out[o:o + int(1.2 * sr)], sr


def env(x, sr, hop=0.002, win=0.005):
    h, w = int(hop * sr), int(win * sr)
    e = []
    for i in range(0, max(1, len(x) - w), h):
        s = sum(v * v for v in x[i:i + w]) / w
        e.append(10 * math.log10(s + 1e-14))
    return e


def fft(a):
    n = len(a)
    if n == 1:
        return a
    ev, od = fft(a[0::2]), fft(a[1::2])
    t = [cmath.exp(-2j * math.pi * k / n) * od[k] for k in range(n // 2)]
    return [ev[k] + t[k] for k in range(n // 2)] + [ev[k] - t[k] for k in range(n // 2)]


def bands(x, sr, t0=0.0, dur=0.12):
    n = 4096
    seg = x[int(t0 * sr):int(t0 * sr) + n]
    seg = seg + [0.0] * (n - len(seg))
    seg = [v * (0.5 - 0.5 * math.cos(2 * math.pi * i / n)) for i, v in enumerate(seg)]
    X = fft([complex(v) for v in seg])
    p = [abs(c) ** 2 for c in X[:n // 2]]
    out = []
    f = 31.5
    while f < 12000:
        lo, hi = f / 2 ** (1 / 6), f * 2 ** (1 / 6)
        a, b = int(lo * n / sr), max(int(lo * n / sr) + 1, int(hi * n / sr))
        out.append(sum(p[a:b]) + 1e-12)
        f *= 2 ** (1 / 3)
    tot = sum(out)
    return [10 * math.log10(v / tot) for v in out]


def lp(x, sr, fc):
    k = 1 - math.exp(-2 * math.pi * fc / sr)
    y, a = [], 0.0
    for v in x:
        a += k * (v - a)
        y.append(a)
    return y


def pitch(x, sr, fc, t0, t1):
    y = lp(lp(x, sr, fc), sr, fc)
    ups = [i - 1 + (-y[i - 1]) / (y[i] - y[i - 1]) for i in range(1, min(len(y), int(t1 * sr))) if y[i - 1] < 0 <= y[i]]
    return [((a + b) / 2 / sr, sr / (b - a)) for a, b in zip(ups, ups[1:]) if (a + b) / 2 / sr > t0]


def at(curve, t):
    best = min(curve, key=lambda c: abs(c[0] - t)) if curve else (t, 1)
    return best[1]


def gpeak(x, sr, t, lo, hi, win=0.06):
    n = int(win * sr)
    a = int(t * sr) - n // 2
    seg = x[max(0, a):a + n]
    seg = [v * (0.5 - 0.5 * math.cos(2 * math.pi * i / len(seg))) for i, v in enumerate(seg)]
    fs, ps = [], []
    m = 120
    for i in range(m):
        f = lo * (hi / lo) ** (i / (m - 1))
        w = 2 * math.pi * f / sr
        c = 2 * math.cos(w)
        s1 = s2 = 0.0
        for v in seg:
            s1, s2 = v + c * s1 - s2, s1
        fs.append(f)
        ps.append(s1 * s1 + s2 * s2 - c * s1 * s2)
    k = max(range(m), key=lambda i: ps[i])
    if 0 < k < m - 1:
        la, lb, lc = (math.log(ps[k - 1] + 1e-30), math.log(ps[k] + 1e-30), math.log(ps[k + 1] + 1e-30))
        d = 0.5 * (la - lc) / (la - 2 * lb + lc) if la - 2 * lb + lc != 0 else 0
        return fs[k] * (hi / lo) ** (d / (m - 1))
    return fs[k]


def render(inst, tune, decay, attack, tone, snappy, path, acc=None):
    env = dict(os.environ)
    if acc is not None:
        env['LINUX9009_ACCENT'] = str(acc)
    subprocess.run([BIN, '--render-voice', path, str(inst), str(tune), str(decay), str(attack), str(tone), str(snappy)],
                   check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env)


def cases():
    for t in (0, 25, 50, 75, 100):
        for d in (0, 50, 100):
            yield 'BD', 0, f'BassDrum/BassDrum909-tune{t:03}-attack000-decay{d:03}.wav', (t / 100, d / 100, 0, 0.5, 0.5), 300
    for t in (0, 25, 50, 75, 100):
        for o in (0, 50, 100):
            yield 'SD', 1, f'SnareDrum/SnareDrum909-tune{t:03}-tone{o:03}-snappy050.wav', (t / 100, 0.5, 0, o / 100, 0.5), None
    F0 = {'LT': (54.33, 80.46, 108.56), 'MT': (73.86, 106.77, 139.06), 'HT': (85.39, 125.43, 163.69)}
    for name, inst, d in (('LT', 2, 'LowTom'), ('MT', 3, 'MidTom'), ('HT', 4, 'HiTom')):
        for j, t in enumerate((0, 50, 100)):
            for dc in (0, 50, 100):
                yield name, inst, f'{d}/{d}909-tune{t:03}-decay{dc:03}.wav', (t / 100, dc / 100, 0, 0.5, 0.5), F0[name][j]
    yield 'BD0', 0, 'BassDrum/BassDrum909-accent000-tune100-attack100-decay100.wav', (1, 1, 1, 0.5, 0.5), 300
    yield 'BDA', 0, 'BassDrum/BassDrum909-accent100-tune100-attack100-decay100.wav', (1, 1, 1, 0.5, 0.5, 1.0), 300
    yield 'SD0', 1, 'SnareDrum/Snare909-accent000-tune050-tone100-snappy100.wav', (0.5, 0.5, 0, 1, 1), None
    yield 'SDA', 1, 'SnareDrum/Snare909-accent100-tune050-tone100-snappy100.wav', (0.5, 0.5, 0, 1, 1, 1.0), None
    for n, i, d in (('LT', 2, 'LowTom'), ('MT', 3, 'MidTom'), ('HT', 4, 'HiTom')):
        yield n + '0', i, f'{d}/{d}-accent000-tune050-decay100.wav', (0.5, 1, 0, 0.5, 0.5), None
        yield n + 'A', i, f'{d}/{d}-accent100-tune050-decay100.wav', (0.5, 1, 0, 0.5, 0.5, 1.0), None
    yield 'RS0', 5, 'RimShot/RimShot909-accent000.wav', (0.5, 0.5, 0, 0.5, 0.5), None
    yield 'RSA', 5, 'RimShot/RimShot909-accent100.wav', (0.5, 0.5, 0, 0.5, 0.5, 1.0), None
    yield 'CP0', 6, 'HandClap/HandClap909-accent000.wav', (0.5, 0.5, 0, 0.5, 0.5), None
    yield 'CPA', 6, 'HandClap/HandClap909-accent100.wav', (0.5, 0.5, 0, 0.5, 0.5, 1.0), None
    yield 'RS', 5, 'RimShot/RimShot909-accent000.wav', (0.5, 0.5, 0, 0.5, 0.5), None
    yield 'CP', 6, 'HandClap/HandClap909-accent000.wav', (0.5, 0.5, 0, 0.5, 0.5), None


tot = {}
lvl = {}
for name, inst, f, k, pfc in cases():
    if ONLY and name not in ONLY and not (len(name) == 3 and name[2] in '0A' and ('ACC' + name[:2] in ONLY or (name[:2] == 'BD' and 'ACC' in ONLY))):
        continue
    ref, sr = read(os.path.join(PACK, f))
    p = os.path.join(OUT, os.path.basename(f))
    render(inst, *k[:5], p, k[5] if len(k) > 5 else None)
    ours, sr2 = read(p)
    er, eo = env(ref, sr), env(ours, sr2)
    pr, po = max(er), max(eo)
    n = min(len(er), len(eo))
    d = [abs(max(er[i] - pr, -50) - max(eo[i] - po, -50)) for i in range(n) if max(er[i] - pr, eo[i] - po) > -40]
    e_err = sum(d) / max(1, len(d))
    br, bo = bands(ref, sr), bands(ours, sr2)
    s_err = sum(abs(a - b) for a, b in zip(br, bo) if max(a, b) > -45) / len(br)
    c_err = None
    if pfc and not name.startswith('BD'):
        cs = []
        for t in (0.02, 0.04, 0.07, 0.1, 0.15, 0.2, 0.3):
            a, b = gpeak(ref, sr, t, 0.85 * pfc, 1.6 * pfc), gpeak(ours, sr2, t, 0.85 * pfc, 1.6 * pfc)
            cs.append(abs(1200 * math.log2(b / a)))
        c_err = sorted(cs)[len(cs) // 2]
    elif pfc:
        cr, co = pitch(ref, sr, pfc, 0.005, 0.25), pitch(ours, sr2, pfc, 0.005, 0.25)
        cs = [abs(1200 * math.log2(at(co, t) / fr)) for t, fr in cr if fr > 0]
        c_err = sorted(cs)[len(cs) // 2] if cs else None
    lr = 10 * math.log10(sum(v * v for v in ref[:int(0.05 * sr)]) + 1e-12)
    lo = 10 * math.log10(sum(v * v for v in ours[:int(0.05 * sr2)]) + 1e-12)
    lvl.setdefault(name, []).append(lo - lr)
    tot.setdefault(name, []).append((e_err, s_err, c_err))
    print(f'{os.path.basename(f):50s} env {e_err:5.2f} dB  spec {s_err:5.2f} dB  pitch {c_err if c_err is None else round(c_err,1)}', flush=True)

print('\nsummary (env dB, spectrum dB, pitch cents, level vs recording dB)')
for name, rows in tot.items():
    e = sum(r[0] for r in rows) / len(rows)
    s = sum(r[1] for r in rows) / len(rows)
    cs = [r[2] for r in rows if r[2] is not None]
    c = sum(cs) / len(cs) if cs else float('nan')
    print(f'{name}: env {e:.2f}  spec {s:.2f}  pitch {c:.1f}  level {sum(lvl[name]) / len(lvl[name]):+.1f}')
for v in ('BD', 'SD', 'LT', 'MT', 'HT', 'RS', 'CP'):
    if v + '0' in lvl and v + 'A' in lvl:
        print(f'ACC{v}: err {abs((lvl[v + "A"][0] - lvl[v + "0"][0])):.2f}  (accent level error, dB)')
