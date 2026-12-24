"""Draws extension/tiles/*.png: the carbon weave and the brushed metal, from the same formulas as native/Engine/Bar.h."""
import math, os, random, struct, zlib
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'extension', 'tiles')
def save(name, w, h, point):
    raw = b''.join(b'\0' + bytes(v for x in range(w) for v in point(x, y)) for y in range(h))
    chunk = lambda kind, data: struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
    with open(os.path.join(OUT, name), 'wb') as f:
        f.write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 4, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b''))
def tone(white, black):
    """White or black with its strength: grey and alpha."""
    return (255, min(255, round(white))) if white >= black else (0, min(255, round(black)))
def carbon(thread):
    def point(x, y):
        white = black = 0
        for s in range(16):
            px, py = x + (s % 4 + .5) / 4, y + (s // 4 + .5) / 4
            step = (int(px / thread) + int(py / thread)) & 3; up = step < 2
            along = (0 if step in (0, 2) else thread) + (py if up else px) % thread
            run, round_ = math.sin(math.pi * along / (2 * thread)), math.sin(math.pi * ((px if up else py) % thread) / thread)
            light = (.34 + .44 * run if up else .16 + .34 * run) * (.62 + .38 * round_) - .3
            if light > 0: white += light * 84
            else: black -= light * 560
        white, black = white / 16, black / 16
        return tone(white - black, 0) if white > black else tone(0, black - white)
    return point
r = random.Random(7); rows = [(r.random() - .5, r.random() * 2 * math.pi, r.random() * 2 * math.pi) for _ in range(256)]
def metal(x, y):
    row, a, b = rows[y]; v = row * .8 + .25 * math.sin(2 * math.pi * x / 512 + a) + .12 * math.sin(6 * math.pi * x / 512 + b)
    return tone(v * 34, 0) if v > 0 else tone(0, -v * 74)
os.makedirs(OUT, exist_ok=True)
save('carbon.png', 20, 20, carbon(5)); save('carbon2.png', 40, 40, carbon(10)); save('metal.png', 512, 256, metal)
