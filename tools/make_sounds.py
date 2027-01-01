"""Makes every sound of Crossbar from nothing: python tools/make_sounds.py  -> assets/*.ogg"""
import numpy as np, subprocess, wave, os, sys
SR = 48000; R = np.random.default_rng(7); OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
t = lambda s: np.arange(int(s * SR)) / SR
def hz(n): return 440 * 2 ** ((n - 69) / 12)
def band(x, lo, hi, soft=.35):
    f = np.fft.rfftfreq(x.shape[-1], 1 / SR) + 1e-3; l = np.log2(f)
    return np.fft.irfft(np.fft.rfft(x) / (1 + np.exp(-(l - np.log2(lo)) / soft * 4)) / (1 + np.exp((l - np.log2(hi)) / soft * 4)), x.shape[-1])
def room(x, secs, wet, lo=250, hi=6000, circular=False, seed=3):
    r = np.random.default_rng(seed); k = t(secs); n = x.shape[1] if circular else x.shape[1] + len(k)
    out = np.zeros((2, n)); out[:, :x.shape[1]] = x
    for c in range(2):
        ir = band(r.standard_normal(len(k)) * np.exp(-k * 6.9 / secs) * np.minimum(k / .012, 1), lo, hi); ir /= np.sqrt((ir ** 2).sum())
        out[c] += wet * np.fft.irfft(np.fft.rfft(x[c], n) * np.fft.rfft(ir, n), n)
    return out
def ping(f, tau, d, a=1., at=.0008): k = t(d); return a * np.sin(2 * np.pi * f * k) * np.exp(-k / tau) * np.minimum(k / at, 1)
def put(b, x, s): i = int(s * SR); b[..., i:i + x.shape[-1]] += x[..., :b.shape[-1] - i]
def save(name, x, peak, q=6):
    x = x / np.abs(x).max() * peak; n = int(.004 * SR)
    if name != "music": x[:, -n:] *= np.linspace(1, 0, n)
    w = wave.open(f"{OUT}/{name}.wav", "wb"); w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((x.T * 32767).round().astype("<i2").tobytes()); w.close()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", f"{OUT}/{name}.wav", "-c:a", "libvorbis", "-q:a", str(q), f"{OUT}/{name}.ogg"], check=True); os.remove(f"{OUT}/{name}.wav")
    rms = 20 * np.log10(np.sqrt((x ** 2).mean()) + 1e-9); print(f"{name:7} {x.shape[1] / SR:6.2f} s  peak {np.abs(x).max():.2f}  loudness {rms:.1f} dB")
def click(f, tau, a): return ping(f, tau, .06, a) + ping(f * .497, tau * 1.4, .06, a * .35) + np.pad(band(R.standard_normal(480), 3000, 14000) * np.exp(-t(.01) / .0012) * .25 * a, (0, 2880 - 480))
two = lambda m, d: np.vstack([np.pad(m, (0, max(0, int(d * SR) - len(m))))] * 2)

save("move", room(two(click(6835, .0055, 1), .06), .10, .10, 1500, 12000), .30)
x = np.zeros((2, int(.5 * SR))); put(x, two(click(6400, .006, .5), .06), 0); put(x, two(ping(1318.5, .050, .4, .55, .003) + ping(2637, .03, .4, .2, .003), .4), .004); put(x, two(ping(1975.5, .075, .4, .5, .003) + ping(3951, .03, .4, .12, .003), .4), .045)
save("enter", room(x, .5, .22, 500, 9000), .34)
x = np.zeros((2, int(.4 * SR))); put(x, two(click(4700, .006, .4), .06), 0); put(x, two(ping(1318.5, .035, .3, .4, .003), .3), .0); put(x, two(ping(880, .06, .3, .5, .004), .3), .04)
save("back", room(x, .45, .2, 400, 8000), .28)
k = t(.22); sw = np.vstack([band(R.standard_normal(len(k)), 1800, 7000) for _ in range(2)]) * np.sin(np.pi * np.clip(k / .16, 0, 1)) ** 2 * .35; put(sw, two(click(5600, .006, .8), .06), 0)
save("panel", room(sw, .3, .2, 800, 9000), .24)
x = np.zeros((2, int(.3 * SR)))
for s in (0, .085): put(x, two(ping(233, .035, .2, 1, .003) + ping(466, .02, .2, .3, .003), .2), s)
save("no", room(x, .25, .12), .26)
# opening: a slow bright chord that swells and rings out
x = np.zeros((2, int(5.2 * SR)))
for i, (n, s) in enumerate([(50, 0), (57, .10), (62, .22), (66, .5), (69, .72), (73, .95), (76, 1.15), (81, 1.4)]):
    d = 4.9 - s; k = t(d); env = (1 - np.exp(-k / .38)) * np.exp(-np.maximum(k - 1.5, 0) / .95)
    for c in range(2):
        det = 1 + (.0011 if c else -.0011) * (1 + i % 3 * .4); y = sum(np.sin(2 * np.pi * hz(n) * det * h * k + R.uniform(0, 6.28)) / h ** 2.1 for h in range(1, 7)); put(x[c], y * env * .30 / (1 + i * .10), s)
for n, s in [(81, 1.35), (85, 1.52), (88, 1.70), (93, 1.92)]:
    y = ping(hz(n), .55, 2.2, .16, .004) + ping(hz(n) * 2.01, .2, 2.2, .05, .003); put(x, np.vstack([y * R.uniform(.6, 1), y * R.uniform(.6, 1)]), s)
save("start", room(x, 3.2, .55, 180, 7000), .55)
# starting a game: air rushing up, a deep soft hit and an open chord
x = np.zeros((2, int(2.4 * SR))); k = t(.9); n = R.standard_normal((2, len(k))); a = band(n, 300, 1500) * (1 - k / .9) + band(n, 1500, 9000) * (k / .9); put(x, a * (k / .9) ** 2.2 * np.minimum((.9 - k) / .06, 1) * .30, 0)
k = t(1.4); put(x, two(np.sin(2 * np.pi * (46 * k + 24 * .09 * (1 - np.exp(-k / .09)))) * np.exp(-k / .32) * np.minimum(k / .004, 1) * .8, 1.4), .82)
for n, g in [(50, .3), (57, .26), (64, .2), (69, .16), (76, .1)]:
    for c in range(2): k = t(1.5); put(x[c], sum(np.sin(2 * np.pi * hz(n) * (1.0012 if c else .9988) * h * k) / h ** 2 for h in range(1, 5)) * np.minimum(k / .05, 1) * np.exp(-k / .55) * g, .84)
save("launch", room(x, 2.2, .4, 120, 7000), .55)

# music: 96 seconds that run into their own beginning
L = 96; N = L * SR; m = np.zeros((2, N)); bells = np.zeros((2, N))
def wrap(b, y, s): i = int(s * SR) % N; idx = (i + np.arange(y.shape[-1])) % N; np.add.at(b, idx, y)
chords = [(38, [57, 62, 66, 69, 76]), (35, [54, 62, 66, 69, 73]), (43, [55, 59, 66, 69, 74]), (40, [55, 59, 64, 71, 74]), (38, [57, 61, 66, 69, 76]), (42, [57, 61, 64, 69, 76]), (43, [55, 62, 66, 71, 74]), (45, [57, 62, 64, 69, 76])]
for i, (bass, notes) in enumerate(chords):
    k = t(17.5); env = np.clip(k / 5, 0, 1) ** 1.5 * np.clip((17.5 - k) / 6.5, 0, 1) ** 1.5; s = i * 12 - 2.5
    for j, n in enumerate(notes):
        lfo = 1 + .22 * np.sin(2 * np.pi * k * (.07 + .013 * j) + j * 2 + i)
        for c in range(2):
            for det in (-.0016, .0013): f = hz(n) * (1 + det * (1 if c else -1) * (1 + j * .2)); wrap(m[c], sum(np.sin(2 * np.pi * f * h * k + R.uniform(0, 6.28)) / h ** (2.0 - .25 * np.sin(j)) for h in range(1, 6)) * env * lfo * .055, s)
    wrap(m[0], np.sin(2 * np.pi * hz(bass) * k) * env * .17, s); wrap(m[1], np.sin(2 * np.pi * hz(bass) * k + .1) * env * .17, s)
    scale = [n + 12 for n in notes[1:]] + [notes[-1] + 24 - 12]
    line = [(1.5, 3), (3.0, 1), (6.0, 2), (9.0, 3)] if i % 2 == 0 else [(0.75, 2), (4.5, 3), (5.25, 1), (8.25, 0)]
    for beat, q in line:
        f = hz(scale[(q + i) % len(scale)]); k2 = t(5); y = (np.sin(2 * np.pi * f * k2) * np.exp(-k2 / 1.1) + .35 * np.sin(2 * np.pi * f * 2.003 * k2) * np.exp(-k2 / .5) + .10 * np.sin(2 * np.pi * f * 5.02 * k2) * np.exp(-k2 / .12)) * np.minimum(k2 / .006, 1) * .055; p = R.uniform(.3, .7)
        for echo, g in ((0, 1), (.75, .42), (1.5, .2)): wrap(bells[0], y * g * (1 - p if echo == .75 else p), i * 12 + beat + echo); wrap(bells[1], y * g * (p if echo == .75 else 1 - p), i * 12 + beat + echo)
air = np.fft.irfft(np.fft.rfft(R.standard_normal((2, N))) * np.exp(-((np.log2(np.fft.rfftfreq(N, 1 / SR) + 1) - 9.6) / .8) ** 2), N); air *= .012 / air.std() * (1 + .6 * np.sin(2 * np.pi * np.arange(N) / SR / 24))
mix = room(m, 4.5, .5, 150, 4500, True) + room(bells, 5.5, .9, 300, 6000, True, 5) + air
save("music", mix, .60, 5); print("step at the loop point", np.abs(mix[:, 0] - mix[:, -1]).max().round(4), "biggest normal step", np.abs(np.diff(mix)).max().round(4))
