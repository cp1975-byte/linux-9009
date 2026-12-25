#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fit the CIRCUIT model's values that the schematic doesn't give (Nelder-Mead on the scores of
tools/score_circuit.py: envelope + spectrum / 2 + pitch / 20 + accent error).

usage: PACK=<pack dir> BIN=<linux9009 built with --features calibrate> \
       python3 -I tools/calibrate_circuit.py VOICES name=start ...

The names are the cal("…") values of src/circuit.rs, passed to the program in LINUX9009_PARTS.
"""
import math, os, re, subprocess, sys
voices = sys.argv[1]
names, x0, bounds = [], [], []
fixed = os.environ.get('FIXED', '')
for a in sys.argv[2:]:
    n, v = a.split('=')
    parts = v.split(':')
    names.append(n); x0.append(math.log(float(parts[0])))
BIN = os.environ['BIN']
PACK = os.environ['PACK']
SCORE = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'score_circuit.py')
cache = {}
def f(x):
    key = tuple(round(v, 4) for v in x)
    if key in cache: return cache[key]
    parts = ','.join(f'{n}={math.exp(v):.6g}' for n, v in zip(names, x))
    if fixed: parts = fixed + ',' + parts
    env = dict(os.environ, LINUX9009_PARTS=parts)
    out = subprocess.run(['python3', '-I', SCORE, PACK, BIN, os.environ.get('RDIR', 'renders'), voices], env=env, capture_output=True, text=True).stdout
    tot = 0
    for m in re.finditer(r'^\w+: env ([\d.]+)  spec ([\d.]+)  pitch ([\d.na]+)', out, re.M):
        e, s, p = float(m[1]), float(m[2]), m[3]
        tot += e + 0.5 * s + (0 if p == 'nan' else float(p) / 20)
    for m in re.finditer(r'^ACC\w*: err ([\d.]+)', out, re.M):
        tot += float(m[1])
    cache[key] = tot
    print(f'{tot:7.3f}  {parts}', flush=True)
    return tot
def nm(f, x0, it=int(os.environ.get('IT', '60')), step=0.4):
    n = len(x0)
    pts = [list(x0)] + [[x0[j] + (step if j == i else 0) for j in range(n)] for i in range(n)]
    vals = [f(p) for p in pts]
    for _ in range(it):
        o = sorted(range(n + 1), key=lambda i: vals[i]); pts = [pts[i] for i in o]; vals = [vals[i] for i in o]
        c = [sum(p[j] for p in pts[:-1]) / n for j in range(n)]
        r = [c[j] + (c[j] - pts[-1][j]) for j in range(n)]; fr = f(r)
        if fr < vals[0]:
            e = [c[j] + 2 * (c[j] - pts[-1][j]) for j in range(n)]; fe = f(e)
            pts[-1], vals[-1] = (e, fe) if fe < fr else (r, fr)
        elif fr < vals[-2]:
            pts[-1], vals[-1] = r, fr
        else:
            k = [c[j] + 0.5 * (pts[-1][j] - c[j]) for j in range(n)]; fk = f(k)
            if fk < vals[-1]: pts[-1], vals[-1] = k, fk
            else:
                pts = [pts[0]] + [[pts[0][j] + 0.5 * (p[j] - pts[0][j]) for j in range(n)] for p in pts[1:]]
                vals = [vals[0]] + [f(p) for p in pts[1:]]
    i = min(range(n + 1), key=lambda i: vals[i])
    return pts[i], vals[i]
x, v = nm(f, x0)
print('BEST', v, ','.join(f'{n}={math.exp(a):.5g}' for n, a in zip(names, x)))
