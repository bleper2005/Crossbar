"""Makes the sounds of the Xbox 360 style menus from nothing. Pitch, length and shape follow measurements of the real
menus (blades: 375 and 328 Hz taps, channels: 516 and 328 Hz, tiles: soft 375 Hz), no original recordings are used."""
import numpy as np, subprocess, wave, os
SR = 48000; R = np.random.default_rng(11); OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
t = lambda s: np.arange(int(s * SR)) / SR
def band(x, lo, hi, soft=.35):
    f = np.fft.rfftfreq(x.shape[-1], 1 / SR) + 1e-3; l = np.log2(f)
    return np.fft.irfft(np.fft.rfft(x) / (1 + np.exp(-(l - np.log2(lo)) / soft * 4)) / (1 + np.exp((l - np.log2(hi)) / soft * 4)), x.shape[-1])
def room(x, secs, wet, lo=250, hi=6000):
    r = np.random.default_rng(3); k = t(secs); n = x.shape[1] + len(k); out = np.zeros((2, n)); out[:, :x.shape[1]] = x
    for c in range(2):
        ir = band(r.standard_normal(len(k)) * np.exp(-k * 6.9 / secs) * np.minimum(k / .012, 1), lo, hi); ir /= np.sqrt((ir ** 2).sum()); out[c] += wet * np.fft.irfft(np.fft.rfft(x[c], n) * np.fft.rfft(ir, n), n)
    return out
def tap(f, tau, d, a=1., at=.006, over=.18): k = t(d); return a * (np.sin(2 * np.pi * f * k) + over * np.sin(2 * np.pi * f * 2.01 * k) * np.exp(-k / tau)) * np.exp(-k / tau) * np.minimum(k / at, 1)
def air(d, lo, hi, peak, tail): # moving air: loudest at "peak", then fading
    k = t(d); e = np.minimum(k / peak, 1) ** 1.6 * np.exp(-np.maximum(k - peak, 0) / tail); s = np.clip(k / d, 0, 1); a = R.standard_normal((2, len(k))); return (band(a, lo, hi) * (1 - s) + band(a, lo * .8, hi * 1.5) * s) * e
def put(b, x, s=0.): i = int(s * SR); x = np.atleast_2d(x); b[:, i:i + x.shape[-1]] += x[..., :b.shape[-1] - i]
def new(s): return np.zeros((2, int(s * SR)))
def save(name, x, peak):
    x = x / np.abs(x).max() * peak; n = int(.006 * SR); x[:, -n:] *= np.linspace(1, 0, n); w = wave.open(f"{OUT}/{name}.wav", "wb"); w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes((x.T * 32767).round().astype("<i2").tobytes()); w.close()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", f"{OUT}/{name}.wav", "-c:a", "libvorbis", "-q:a", "5", f"{OUT}/{name}.ogg"], check=True); os.remove(f"{OUT}/{name}.wav")
    f = np.abs(np.fft.rfft(x[0])); print(f"{name:16} {x.shape[1] / SR:5.2f} s  strongest {np.fft.rfftfreq(x.shape[1], 1 / SR)[f.argmax()]:6.0f} Hz")
hz = lambda n: 440 * 2 ** ((n - 69) / 12)
def chord(notes, d, rise, fall, bright=2.):
    x = new(d); k = t(d)
    for i, n in enumerate(notes):
        for c in range(2): x[c] += sum(np.sin(2 * np.pi * hz(n) * (1.0011 if c else .9989) * h * k + R.uniform(0, 6)) / h ** bright for h in range(1, 6)) * (1 - np.exp(-np.maximum(k - i * .06, 0) / rise)) * np.exp(-np.maximum(k - rise * 2, 0) / fall) * .2
    return x

# blades (2005)
x = new(.2); put(x, tap(375, .030, .2)); put(x, band(R.standard_normal((2, 9600)), 3000, 9000) * np.exp(-t(.2) / .05) * .02); save("blades_move", room(x, .12, .10), .30)
x = new(.26); put(x, tap(328, .042, .26)); put(x, tap(656, .02, .2, .25)); save("blades_enter", room(x, .18, .12), .32)
x = new(.8); put(x, tap(328, .035, .2, .9)); put(x, air(.78, 420, 1500, .13, .17) * .9, .02); put(x, air(.7, 1500, 5200, .10, .12) * .35, .03); put(x, tap(375, .03, .2, .45), .30); save("blades_tab", room(x, .3, .18), .36)
x = new(.5); put(x, tap(328, .03, .2, .55)); put(x, air(.5, 480, 1300, .10, .11) * .7); save("blades_page", room(x, .3, .16), .28)
x = new(.45); put(x, tap(281, .038, .2, .7)); put(x, air(.42, 380, 1000, .07, .10) * .6); save("blades_back", room(x, .25, .14), .27)
x = new(3.0); put(x, air(2.6, 260, 1500, .9, .5) * .8); put(x, chord([50, 57, 62, 69], 2.6, .5, .7) * .9, .35); put(x, tap(1319, .35, 1.4, .22, .01), 1.05); put(x, tap(1760, .3, 1.2, .14, .01), 1.2); save("blades_start", room(x, 1.8, .45, 180, 7000), .42)
# channels (2008 and 2010)
x = new(.24); put(x, tap(516, .040, .24)); save("channels_move", room(x, .18, .14), .22)
x = new(.26); put(x, tap(469, .045, .26)); put(x, air(.24, 700, 2200, .04, .05) * .25); save("channels_tab", room(x, .2, .15), .24)
x = new(.7); put(x, tap(516, .15, .7, .9)); put(x, tap(703, .14, .6, .6), .045); put(x, tap(1031, .09, .5, .25), .07); save("channels_enter", room(x, .5, .22), .32)
x = new(.75); put(x, tap(516, .12, .7, .7)); put(x, tap(775, .11, .6, .45), .05); put(x, air(.7, 350, 1200, .14, .16) * .5); save("channels_page", room(x, .5, .22), .32)
x = new(.18); put(x, tap(328, .034, .18)); save("channels_back", room(x, .25, .16), .28)
x = new(3.0); put(x, air(1.5, 500, 3500, .85, .2) * .55); put(x, chord([57, 64, 69, 73, 76], 2.0, .10, .75, 1.8), .95); put(x, tap(1760, .4, 1.5, .2, .006), 1.0); save("channels_start", room(x, 1.8, .4, 200, 8000), .42)
# tiles (2011 and later)
x = new(.2); put(x, air(.2, 330, 1500, .045, .05) * .5); put(x, tap(375, .03, .15, .35, .012)); save("tiles_move", room(x, .12, .10), .15)
x = new(.2); put(x, air(.2, 220, 900, .055, .05)); save("tiles_tab", room(x, .15, .12), .20)
x = new(.1); put(x, tap(375, .020, .1)); save("tiles_enter", room(x, .15, .10), .30)
x = new(.5); put(x, tap(375, .02, .1, .8)); put(x, tap(494, .10, .45, .30, .08), .03); put(x, air(.45, 320, 900, .13, .11) * .55); save("tiles_page", room(x, .3, .16), .28)
x = new(.32); put(x, air(.3, 230, 760, .06, .07) * .8); put(x, tap(281, .025, .12, .5)); save("tiles_back", room(x, .2, .12), .24)
x = new(3.0); put(x, air(1.4, 420, 3000, .95, .16) * .5); put(x, chord([52, 59, 64, 68, 71, 76], 2.0, .08, .8, 1.9), 1.0); put(x, tap(1319, .4, 1.5, .18, .006), 1.05); save("tiles_start", room(x, 1.8, .4, 200, 8000), .42)
