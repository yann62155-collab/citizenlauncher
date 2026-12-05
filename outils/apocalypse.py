# Illustration de THE LAST DAY : ville en ruines, maisons barricadées, Safe Zone, rôdeurs.
# Détails : fenêtres brisées ou condamnées par des planches, toits effondrés, fissures, tags,
# lierre, incendies, fumée, gravats, voitures brûlées, mirador et barbelés.
import math, random
from PIL import Image, ImageDraw, ImageFilter

W, H = 1920, 1200          # rendu en grand puis réduit (anti-aliasing)
OUT = (960, 600)
R = random.Random(7)

img = Image.new("RGB", (W, H))
px = img.load()
# Ciel : gris-vert sale, lueur d'incendie sur l'horizon
for y in range(H):
    t = y / H
    top, mid, hor = (16, 20, 22), (58, 64, 60), (120, 96, 70)
    if t < 0.5:
        k = t / 0.5; c = [int(top[i] + (mid[i] - top[i]) * k) for i in range(3)]
    else:
        k = min(1, (t - 0.5) / 0.3); c = [int(mid[i] + (hor[i] - mid[i]) * k) for i in range(3)]
    for x in range(W):
        px[x, y] = tuple(c)

def layer():
    return Image.new("RGBA", (W, H), (0, 0, 0, 0))

def paste(l, blur=0):
    global img
    if blur:
        l = l.filter(ImageFilter.GaussianBlur(blur))
    img.paste(l, (0, 0), l)

# Nuages lourds
l = layer(); d = ImageDraw.Draw(l)
for _ in range(70):
    x, y, r = R.randint(-200, W), R.randint(-40, 420), R.randint(90, 260)
    d.ellipse((x, y, x + r * 2, y + r), fill=(30, 34, 34, R.randint(50, 110)))
paste(l, 30)
# Lueur d'incendie lointaine
l = layer(); d = ImageDraw.Draw(l)
d.ellipse((150, 700, 900, 1000), fill=(255, 110, 40, 70))
d.ellipse((1250, 760, 1800, 1000), fill=(255, 120, 50, 45))
paste(l, 80)

BRICK = [(52, 44, 40), (46, 42, 40), (40, 40, 42), (56, 50, 44)]

def ruin_block(d, x, base, w, h, col, detail=True):
    """Immeuble en ruine : sommet cassé, fenêtres brisées/éclairées/condamnées, fissures, tags."""
    top = base - h
    pts = [(x, base), (x, top + R.randint(0, 30))]
    steps = R.randint(3, 6)
    for i in range(1, steps + 1):
        pts.append((x + w * i / steps, top + R.randint(-10, 80) * (1 if R.random() < 0.6 else 0)))
    pts.append((x + w, base))
    d.polygon(pts, fill=col)
    if not detail:
        return
    # fenêtres
    for wy in range(int(top + 50), base - 40, 46):
        for wx in range(int(x + 14), int(x + w - 30), 34):
            r = R.random()
            box = (wx, wy, wx + 18, wy + 26)
            if r < 0.40:
                d.rectangle(box, fill=(14, 15, 16))                       # vide, noir
                d.polygon([(wx, wy), (wx + R.randint(4, 14), wy), (wx, wy + R.randint(6, 18))], fill=(70, 78, 80))  # éclat de vitre
            elif r < 0.55:
                d.rectangle(box, fill=(20, 20, 20))
                for k in range(3):                                          # planches clouées
                    yy = wy + 4 + k * 8
                    d.polygon([(wx - 3, yy + R.randint(-2, 2)), (wx + 21, yy + R.randint(-3, 3)), (wx + 21, yy + 5), (wx - 3, yy + 5)], fill=(96, 74, 48))
            elif r < 0.60:
                d.rectangle(box, fill=(255, 150, 60))                       # incendie à l'intérieur
            elif r < 0.66:
                d.rectangle(box, fill=(150, 140, 110))                      # lumière faible (survivants ?)
            else:
                d.rectangle(box, fill=(col[0] + 12, col[1] + 12, col[2] + 12))
    # fissures
    for _ in range(R.randint(2, 4)):
        cx, cy = x + R.randint(10, w - 10), top + R.randint(60, max(61, h - 40))
        for _ in range(5):
            nx, ny = cx + R.randint(-14, 14), cy + R.randint(10, 26)
            d.line((cx, cy, nx, ny), fill=(18, 18, 18), width=2)
            cx, cy = nx, ny
    # lierre qui grimpe
    for _ in range(R.randint(0, 2)):
        vx = x + R.randint(0, w)
        for k in range(R.randint(8, 22)):
            vy = base - k * 9
            d.ellipse((vx - 6 + R.randint(-5, 5), vy - 5, vx + 6 + R.randint(-5, 5), vy + 5), fill=(36, 58, 34))

def house(d, x, base, s=1.0, wall=(60, 52, 46), burned=False):
    """Maison de banlieue abandonnée : toit éventré, porche, fenêtres condamnées, porte arrachée."""
    w, h = int(230 * s), int(130 * s)
    top = base - h
    d.rectangle((x, top, x + w, base), fill=wall)
    # bardage horizontal
    for yy in range(top + 8, base, int(12 * s)):
        d.line((x, yy, x + w, yy), fill=(wall[0] - 10, wall[1] - 10, wall[2] - 10), width=1)
    # toit, avec un trou
    roof = [(x - 18 * s, top), (x + w / 2, top - 90 * s), (x + w + 18 * s, top)]
    d.polygon(roof, fill=(34, 30, 30))
    hole = [(x + w * 0.55, top - 10 * s), (x + w * 0.62, top - 48 * s), (x + w * 0.72, top - 30 * s), (x + w * 0.78, top - 4 * s)]
    d.polygon(hole, fill=(10, 10, 10))
    for k in range(4):  # chevrons à nu
        bx = x + w * (0.57 + k * 0.05)
        d.line((bx, top - 2, bx + 8 * s, top - 40 * s + k * 6), fill=(80, 60, 40), width=max(1, int(3 * s)))
    # cheminée
    d.rectangle((x + w * 0.2, top - 70 * s, x + w * 0.2 + 22 * s, top - 30 * s), fill=(48, 36, 32))
    # porche
    d.rectangle((x + w * 0.35, base - 70 * s, x + w * 0.65, base - 62 * s), fill=(44, 40, 38))
    for px_ in (x + w * 0.36, x + w * 0.64):
        d.rectangle((px_ - 3 * s, base - 62 * s, px_ + 3 * s, base), fill=(44, 40, 38))
    # porte arrachée (pendue de travers)
    dx = x + w * 0.45
    d.rectangle((dx, base - 56 * s, dx + 26 * s, base), fill=(12, 12, 12))
    d.polygon([(dx + 26 * s, base - 56 * s), (dx + 40 * s, base - 50 * s), (dx + 38 * s, base + 2), (dx + 26 * s, base)], fill=(70, 50, 34))
    # fenêtres barricadées
    for wx in (x + w * 0.1, x + w * 0.72):
        wy = top + 30 * s
        d.rectangle((wx, wy, wx + 40 * s, wy + 36 * s), fill=(16, 16, 16))
        for k in range(3):
            yy = wy + 4 * s + k * 11 * s
            d.polygon([(wx - 5 * s, yy), (wx + 45 * s, yy + R.randint(-6, 6)), (wx + 45 * s, yy + 7 * s), (wx - 5 * s, yy + 7 * s)], fill=(104, 80, 52))
        d.line((wx - 4 * s, wy + 2, wx + 44 * s, wy + 34 * s), fill=(90, 70, 46), width=max(2, int(4 * s)))
    # tag « SURVIVORS INSIDE ? » façon peinture rouge
    d.text((x + w * 0.12, base - 34 * s), "X", fill=(160, 30, 24))
    d.line((x + w * 0.70, base - 40 * s, x + w * 0.86, base - 24 * s), fill=(160, 30, 24), width=3)
    d.line((x + w * 0.86, base - 40 * s, x + w * 0.70, base - 24 * s), fill=(160, 30, 24), width=3)
    if burned:
        d.polygon([(x, top), (x + w * 0.3, top - 20 * s), (x + w * 0.4, base), (x, base)], fill=(24, 20, 18))
    # clôture cassée devant
    for k in range(10):
        fx = x - 30 * s + k * 18 * s
        if R.random() < 0.75:
            ang = R.uniform(-0.35, 0.35)
            d.line((fx, base + 4, fx + 30 * s * math.sin(ang), base - 34 * s), fill=(150, 140, 120), width=max(2, int(4 * s)))
    d.line((x - 30 * s, base - 18 * s, x + 150 * s, base - 12 * s), fill=(140, 130, 112), width=max(2, int(3 * s)))

def car(d, x, base, s=1.0, burned=True, flipped=False):
    body = (40, 30, 26) if burned else (90, 30, 26)
    if flipped:
        d.rounded_rectangle((x, base - 34 * s, x + 150 * s, base), radius=int(10 * s), fill=body)
        d.polygon([(x + 30 * s, base), (x + 50 * s, base + 0), (x + 40 * s, base - 4)], fill=body)
        for wx in (x + 30 * s, x + 118 * s):
            d.ellipse((wx - 17 * s, base - 60 * s, wx + 17 * s, base - 26 * s), fill=(14, 14, 14))
        return
    d.rounded_rectangle((x, base - 40 * s, x + 160 * s, base - 10 * s), radius=int(8 * s), fill=body)
    d.polygon([(x + 30 * s, base - 40 * s), (x + 50 * s, base - 70 * s), (x + 112 * s, base - 70 * s), (x + 134 * s, base - 40 * s)], fill=body)
    d.polygon([(x + 54 * s, base - 64 * s), (x + 80 * s, base - 64 * s), (x + 80 * s, base - 42 * s), (x + 40 * s, base - 42 * s)], fill=(10, 10, 10))
    d.polygon([(x + 86 * s, base - 64 * s), (x + 108 * s, base - 64 * s), (x + 126 * s, base - 42 * s), (x + 86 * s, base - 42 * s)], fill=(10, 10, 10))
    for wx in (x + 36 * s, x + 124 * s):
        d.ellipse((wx - 16 * s, base - 28 * s, wx + 16 * s, base + 4 * s), fill=(12, 12, 12))
    if burned:
        for _ in range(12):
            rx, ry = x + R.randint(0, int(150 * s)), base - R.randint(12, int(66 * s))
            d.ellipse((rx - 4, ry - 3, rx + 4, ry + 3), fill=(110, 58, 30))

def smoke(x, y, height, width=120):
    l = layer(); d = ImageDraw.Draw(l)
    for k in range(26):
        t = k / 26
        cx = x + math.sin(t * 5) * 40 * t + t * 160
        cy = y - t * height
        r = width * (0.3 + t)
        d.ellipse((cx - r, cy - r * 0.6, cx + r, cy + r * 0.6), fill=(34, 32, 30, int(170 * (1 - t))))
    paste(l, 14)

def fire(x, y, s=1.0):
    l = layer(); d = ImageDraw.Draw(l)
    d.ellipse((x - 90 * s, y - 70 * s, x + 90 * s, y + 30 * s), fill=(255, 120, 40, 90))
    paste(l, 30)
    d = ImageDraw.Draw(img, "RGBA")
    for _ in range(14):
        fx = x + R.randint(int(-30 * s), int(30 * s))
        fh = R.randint(int(20 * s), int(60 * s))
        d.polygon([(fx - 10 * s, y), (fx, y - fh), (fx + 10 * s, y)], fill=(255, R.randint(120, 200), 40, 220))

# Fumées lointaines
smoke(420, 820, 600, 110)
smoke(1500, 840, 520, 90)

# Plan lointain : silhouettes de tours
d = ImageDraw.Draw(img, "RGBA")
x = -40
while x < W:
    w = R.randint(90, 190)
    ruin_block(d, x, 900, w, R.randint(260, 600), (44, 50, 50, 255), detail=False)
    x += w + R.randint(-10, 20)
# brume entre les plans
l = layer(); dd = ImageDraw.Draw(l)
for i in range(9):
    dd.ellipse((-300 + i * 260, 740, 300 + i * 260, 960), fill=(130, 130, 115, 70))
paste(l, 50)

# Plan moyen : immeubles détaillés
d = ImageDraw.Draw(img, "RGBA")
x = -30
while x < W - 600:
    w = R.randint(150, 260)
    ruin_block(d, x, 980, w, R.randint(260, 470), R.choice(BRICK) + (255,))
    x += w + R.randint(10, 40)
fire(560, 760, 1.1)

# Mur de la Safe Zone (béton, tôles, sacs de sable) + mirador à droite
d = ImageDraw.Draw(img, "RGBA")
wall_top = 820
d.rectangle((1180, wall_top, W, 1010), fill=(52, 56, 54))
for i in range(1180, W, 90):
    d.rectangle((i, wall_top, i + 86, 1010), outline=(40, 42, 41), width=3)
    if R.random() < 0.5:
        d.line((i + 20, wall_top + 30, i + 60, wall_top + 110), fill=(36, 38, 37), width=3)
for i in range(1180, W, 16):                                       # barbelés
    d.arc((i, wall_top - 22, i + 24, wall_top + 2), 0, 360, fill=(110, 110, 100), width=2)
d.text((1290, 900), "SAFE ZONE  A", fill=(150, 146, 120))
d.text((1300, 930), "NO ENTRY - INFECTED", fill=(150, 40, 30))
for k in range(7):                                                 # sacs de sable
    sx = 1190 + k * 52
    d.ellipse((sx, 980, sx + 60, 1012), fill=(110, 96, 70))
    d.ellipse((sx + 26, 958, sx + 86, 990), fill=(100, 88, 64))
S = (14, 15, 15, 255)
tx = 1600
d.rectangle((tx, 520, tx + 150, 560), fill=S)
d.polygon([(tx - 20, 520), (tx + 75, 450), (tx + 170, 520)], fill=S)
d.rectangle((tx + 10, 560, tx + 140, 650), outline=S, width=8)
for (a, b) in [((tx + 16, 650), (tx - 10, 1010)), ((tx + 134, 650), (tx + 160, 1010)), ((tx + 16, 650), (tx + 160, 1010)), ((tx + 134, 650), (tx - 10, 1010))]:
    d.line((a, b), fill=S, width=10)
l = layer(); bd = ImageDraw.Draw(l)
bd.polygon([(tx + 75, 600), (1000, 250), (1180, 120)], fill=(255, 250, 210, 50))
paste(l, 18)
d = ImageDraw.Draw(img, "RGBA")
d.ellipse((tx + 60, 586, tx + 90, 616), fill=(255, 250, 215))

# Premier plan : maisons de banlieue abandonnées
house(d, 40, 1040, 1.05, wall=(84, 74, 60))
house(d, 330, 1050, 0.9, wall=(56, 58, 60), burned=True)
house(d, 820, 1045, 1.0, wall=(92, 78, 58))
smoke(470, 880, 380, 70)

# Sol, route fissurée, gravats
d = ImageDraw.Draw(img, "RGBA")
d.rectangle((0, 1040, W, H), fill=(20, 20, 19))
d.rectangle((0, 1090, W, 1140), fill=(30, 30, 29))
for k in range(0, W, 140):
    d.rectangle((k, 1112, k + 70, 1118), fill=(120, 110, 70))      # marquage effacé
for _ in range(18):
    cx = R.randint(0, W); cy = R.randint(1090, 1140)
    for _ in range(4):
        nx, ny = cx + R.randint(-30, 30), cy + R.randint(-6, 6)
        d.line((cx, cy, nx, ny), fill=(12, 12, 12), width=2); cx, cy = nx, ny
for _ in range(90):                                                # gravats
    gx, gy, gr = R.randint(0, W), R.randint(1030, 1080), R.randint(4, 16)
    d.polygon([(gx, gy), (gx + gr, gy - gr // 2), (gx + gr * 2, gy), (gx + gr, gy + 4)], fill=R.choice([(60, 54, 48), (48, 46, 44), (70, 60, 50)]))

# Voitures abandonnées / brûlées
car(d, 640, 1100, 1.3, burned=True)
car(d, 1040, 1105, 1.2, burned=True, flipped=True)
fire(760, 1030, 0.6)
car(d, 1420, 1110, 1.1, burned=True)

# Rôdeurs
def walker(d, zx, zy, s):
    c = (10, 11, 11, 255)
    d.ellipse((zx - 9 * s, zy - 92 * s, zx + 9 * s, zy - 74 * s), fill=c)
    d.polygon([(zx - 12 * s, zy - 74 * s), (zx + 12 * s, zy - 74 * s), (zx + 9 * s, zy - 32 * s), (zx - 9 * s, zy - 32 * s)], fill=c)
    d.line((zx - 6 * s, zy - 32 * s, zx - 14 * s, zy), fill=c, width=int(6 * s))
    d.line((zx + 6 * s, zy - 32 * s, zx + 8 * s, zy), fill=c, width=int(6 * s))
    d.line((zx + 9 * s, zy - 68 * s, zx + 34 * s, zy - 58 * s), fill=c, width=int(5 * s))
    d.line((zx - 9 * s, zy - 68 * s, zx + 26 * s, zy - 52 * s), fill=c, width=int(5 * s))
for zx, s in [(150, 1.2), (560, 1.0), (1000, 1.15), (1080, 0.9), (1300, 1.05), (1360, 0.95), (1820, 1.1)]:
    walker(d, zx, 1090 + R.randint(-6, 10), s)

# Vignette + étalonnage froid
img = img.resize(OUT, Image.LANCZOS)
w, h = OUT
vig = Image.new("L", OUT, 0); v = ImageDraw.Draw(vig)
for i in range(60):
    v.rectangle((i * 4, i * 3, w - i * 4, h - i * 3), fill=int(i * 4.2))
vig = vig.filter(ImageFilter.GaussianBlur(30))
img = Image.composite(img, Image.new("RGB", OUT, (6, 8, 8)), vig)
img.save("/home/claude/repo-citizenlauncher/assets/apocalypse.png", optimize=True)
print("ok")
