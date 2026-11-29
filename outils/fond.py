# Génère l'illustration de fond du launcher Citizen (château au crépuscule + dragon).
import math, random
from PIL import Image, ImageDraw, ImageFilter
W,H=960,600; random.seed(7)
img=Image.new("RGB",(W,H)); px=img.load()
top=(14,10,22); mid=(92,30,28); hor=(201,120,50)
for y in range(H):
    t=y/H
    if t<0.62:
        k=t/0.62; c=[int(top[i]+(mid[i]-top[i])*k**1.6) for i in range(3)]
    else:
        k=(t-0.62)/0.38; c=[int(mid[i]+(hor[i]-mid[i])*min(1,k*1.4)) for i in range(3)]
    for x in range(W): px[x,y]=tuple(c)
d=ImageDraw.Draw(img,"RGBA")
for _ in range(220):
    x,y=random.randint(0,W),random.randint(0,int(H*.45)); a=random.randint(60,220)
    d.point((x,y),fill=(255,240,210,a))
# lune
glow=Image.new("RGBA",(W,H),(0,0,0,0)); g=ImageDraw.Draw(glow)
g.ellipse((390,30,570,210),fill=(255,220,150,70)); glow=glow.filter(ImageFilter.GaussianBlur(40)); img.paste(glow,(0,0),glow)
d=ImageDraw.Draw(img,"RGBA"); d.ellipse((445,85,515,155),fill=(245,228,190,255)); d.ellipse((462,82,532,152),fill=(60,24,32,235))
def ridge(base,amp,col,seed,rough=0.012):
    random.seed(seed); pts=[(0,H)]; ph=[random.random()*6 for _ in range(4)]
    for x in range(0,W+8,8):
        y=base-amp*(0.55*math.sin(x*rough+ph[0])+0.3*math.sin(x*rough*2.3+ph[1])+0.15*math.sin(x*rough*5.1+ph[2]))
        pts.append((x,y))
    pts.append((W,H)); d.polygon(pts,fill=col)
ridge(400,70,(58,26,34,255),1); ridge(440,50,(38,18,26,255),2,0.016)
# brume
fog=Image.new("RGBA",(W,H),(0,0,0,0)); f=ImageDraw.Draw(fog)
for i in range(6): f.ellipse((-100+i*190,420,200+i*190,520),fill=(210,140,90,40))
fog=fog.filter(ImageFilter.GaussianBlur(25)); img.paste(fog,(0,0),fog); d=ImageDraw.Draw(img,"RGBA")
# colline + château
S=(16,10,14,255)
d.polygon([(0,H),(0,505),(120,488),(260,470),(380,452),(470,448),(560,470),(700,500),(W,520),(W,H)],fill=S)
def tower(x,w,h,base=455,roof=True):
    d.rectangle((x,base-h,x+w,base+5),fill=S)
    if roof: d.polygon([(x-5,base-h),(x+w/2,base-h-w*1.3),(x+w+5,base-h)],fill=S)
    else:
        for i in range(0,w,8): d.rectangle((x+i,base-h-8,x+i+4,base-h),fill=S)
    return base-h
d.rectangle((300,385,520,455),fill=S)
for i in range(300,520,12): d.rectangle((i,377,i+6,385),fill=S)
t=tower(390,46,150); d.line((413,t-60,413,t-90),fill=S,width=3); d.polygon([(414,t-90),(440,t-84),(414,t-78)],fill=(122,31,31,255))
tower(330,30,110); tower(462,30,120); tower(285,26,85,roof=False); tower(512,26,90,roof=False); tower(360,20,80)
for (x,y) in [(400,330),(422,330),(342,375),(474,370),(320,410),(440,405),(500,415),(380,410)]:
    d.rectangle((x,y,x+5,y+9),fill=(255,190,90,255))
win=Image.new("RGBA",(W,H),(0,0,0,0)); wd=ImageDraw.Draw(win)
for (x,y) in [(400,330),(422,330),(342,375),(474,370),(320,410),(440,405),(500,415),(380,410)]: wd.ellipse((x-8,y-6,x+13,y+15),fill=(255,170,60,90))
win=win.filter(ImageFilter.GaussianBlur(6)); img.paste(win,(0,0),win); d=ImageDraw.Draw(img,"RGBA")
# arbres
random.seed(3)
for x in list(range(0,270,14))+list(range(560,W,13)):
    y=500+random.randint(-10,15)+(0 if x<270 else 10); h=random.randint(30,60)
    d.polygon([(x-10,y),(x,y-h),(x+10,y)],fill=(10,7,10,255))
# dragon
def dragon(cx,cy,s):
    c=(20,10,16,255)
    d.polygon([(cx-30*s,cy),(cx+28*s,cy-4*s),(cx+40*s,cy-10*s),(cx+30*s,cy+2*s),(cx-10*s,cy+6*s)],fill=c)
    d.polygon([(cx-2*s,cy-2*s),(cx-30*s,cy-48*s),(cx-18*s,cy-30*s),(cx-6*s,cy-40*s),(cx+4*s,cy-26*s),(cx+16*s,cy-34*s),(cx+12*s,cy-2*s)],fill=c)
    d.polygon([(cx-30*s,cy),(cx-60*s,cy+10*s),(cx-75*s,cy+4*s),(cx-62*s,cy+16*s),(cx-28*s,cy+6*s)],fill=c)
dragon(190,290,1.1); dragon(600,215,0.55)
# braises
emb=Image.new("RGBA",(W,H),(0,0,0,0)); e=ImageDraw.Draw(emb); random.seed(11)
for _ in range(70):
    x,y=random.randint(0,W),random.randint(250,H); r=random.choice([1,1,2])
    e.ellipse((x-r,y-r,x+r,y+r),fill=(255,160,60,random.randint(90,200)))
img.paste(emb,(0,0),emb)
# vignette
vig=Image.new("L",(W,H),0); v=ImageDraw.Draw(vig)
for i in range(60): v.rectangle((i*4,i*3,W-i*4,H-i*3),fill=int(i*4.2))
vig=vig.filter(ImageFilter.GaussianBlur(30)); dark=Image.new("RGB",(W,H),(8,6,6))
img=Image.composite(img,dark,vig)
img.save("/home/claude/citizenlauncher/assets/fond.png",optimize=True)
