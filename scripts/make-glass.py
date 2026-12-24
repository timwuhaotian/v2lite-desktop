"""Render v2lite's switch optics at 3x and the frosted field at 2x (NumPy + Pillow)."""
from pathlib import Path

import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parents[1] / 'resources'


def grid(w, h, scale):
    y, x = np.mgrid[:h*scale, :w*scale].astype(float)
    return (x + .5)/scale - w/2, (y + .5)/scale - h/2


def mix(a, b, f):
    f = np.clip(f, 0, 1)[..., None]
    return a * (1-f) + b * f


def bell(x):
    return np.exp(-x*x)


def save(name, rgb, alpha):
    rgba = np.dstack((rgb, 255*np.clip(alpha, 0, 1)))
    Image.fromarray(np.rint(rgba).astype('uint8')).save(OUT / f'{name}.png', optimize=True)


# Three intersecting folds. Keep the lower half clear for the status line.
x, y = grid(420, 560, 2)
aqua = [91, 222, 233]
iris = [132, 127, 252]
color = mix(aqua, iris, (x+185)/370)
field = mix([248, 251, 255], color, .46*bell(y/120))
for line, width, strength in [
    (77*np.sin(x/146) - 32, 104, .41),
    (-92*np.sin(x/160 + .16) + 3, 68, .54),
    (-88*np.sin(x/125) + 37, 58, .32),
]:
    d = (y-line)/width
    field = mix(field, color, strength*bell(d+.25))
    field = mix(field, [255, 255, 255], strength*bell(d-.32)*np.clip(d*25+1, 0, 1))
    field = mix(field, [255, 255, 255], .42*bell(d*70)*(1 - bell(x/90)))
save('tide', field, .94*bell((y/195)**2))

# Signed distance to a stadium. The normals light the polished lip and
# cast a soft inner shadow at the far wall of the channel.
white = [255, 255, 255]
x, y = grid(304, 120, 3)
r = np.hypot(np.maximum(0, abs(x)-92), y)
d = 60-r
normal = y/np.maximum(r, 48)
track = mix([148, 186, 219], [162, 168, 216], (x+110)/220)
track = mix(track, white, .34 + .17*normal + .08*bell((d-14)/10))
track = mix(track, [53, 76, 131], (.25-.18*normal)*np.exp(-np.maximum(0, d-6)/6))
rim = mix([184, 205, 239], white, .48-.42*normal)
track = mix(track, rim, 1-np.clip(d-5, 0, 1))
track = mix(track, white, .94*bell((d-.8)/1.2) + .62*bell((d-4.8)/.8))
save('track', track, np.clip(3*d, 0, 1)*(.84+.15*bell(d/9)))

x, y = grid(100, 100, 3)
d = 50-np.hypot(x, y)
knob = mix(white, [213, 225, 248], .43 + y/95 + x/275)
knob = mix(knob, [161, 186, 228], .4*bell((d-3)/3))
knob = mix(knob, white, .95*bell((d-1)/1.1) + .6*bell((d-6)/4))
save('lens', knob, np.clip(d*3, 0, 1)*.97)
