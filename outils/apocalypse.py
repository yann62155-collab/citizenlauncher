# Illustration de THE LAST DAY : ville en ruines, Safe Zone (mirador, grillage), bus abandonné, rôdeurs, brume.
import math, random
from PIL import Image, ImageDraw, ImageFilter
W,H=960,600; random.seed(21)
img=Image.new("RGB",(W,H)); px=img.load()
top=(22,26,28); mid=(70,78,74); hor=(150,140,110)
for y in range(H):
    t=y/H
    if t<0.55: k=t/0.55; c=[int(top[i]+(mid[i]-top[i])*k) for i in range(3)]
    else: k=min(1,(t-0.55)/0.25); c=[int(mid[i]+(hor[i]-mid[i])*k*0.6) for i in range(3)]
    for x in range(W): px[x,y]=tuple(c)
d=ImageDraw.Draw(img,"RGBA")
# nuages
cl=Image.new("RGBA",(W,H),(0,0,0,0)); cd=ImageDraw.Draw(cl)
for _ in range(40):
    x,y=random.randint(-100,W),random.randint(0,200); r=random.randint(60,160)
    cd.ellipse((x,y,x+r*2,y+r),fill=(40,44,44,random.randint(40,90)))
cl=cl.filter(ImageFilter.GaussianBlur(18)); img.paste(cl,(0,0),cl); d=ImageDraw.Draw(img,"RGBA")
# immeubles en ruine (deux plans)
def ruins(base,col,hmin,hmax,seed):
    random.seed(seed); x=-20
    while x<W:
        w=random.randint(40,95); h=random.randint(hmin,hmax)
        top_y=base-h
        pts=[(x,base),(x,top_y)]
        # sommet cassé
        steps=random.randint(2,5)
        for i in range(1,steps+1):
            pts.append((x+w*i/steps, top_y+random.randint(-15,35)))
        pts.append((x+w,base)); d.polygon(pts,fill=col)
        # fenêtres vides
        for wy in range(int(top_y+20),base-10,18):
            for wx in range(x+6,x+w-8,14):
                if random.random()<0.55: d.rectangle((wx,wy,wx+6,wy+9),fill=(col[0]+18,col[1]+20,col[2]+18,255))
        x+=w+random.randint(-5,15)
ruins(470,(48,54,52,255),120,300,1)
fog=Image.new("RGBA",(W,H),(0,0,0,0)); f=ImageDraw.Draw(fog)
for i in range(7): f.ellipse((-150+i*170,360,180+i*170,470),fill=(150,150,130,60))
fog=fog.filter(ImageFilter.GaussianBlur(28)); img.paste(fog,(0,0),fog); d=ImageDraw.Draw(img,"RGBA")
ruins(520,(30,34,33,255),60,200,2)
S=(14,16,16,255)
d.rectangle((0,520,W,H),fill=S)
# mur de la Safe Zone + mirador (à droite)
d.rectangle((560,420,W,530),fill=(36,40,38,255))
for i in range(560,W,40): d.line((i,420,i,530),fill=(28,30,29,255),width=2)
d.text((640,450),"SAFE ZONE",fill=(120,120,105,255))
tx=800; d.rectangle((tx,250,tx+70,270),fill=S); d.polygon([(tx-10,250),(tx+35,215),(tx+80,250)],fill=S)
d.rectangle((tx+5,270,tx+65,330),outline=S,width=4)
for (a,b) in [((tx+8,330),(tx-5,525)),((tx+62,330),(tx+75,525)),((tx+8,330),(tx+75,525)),((tx+62,330),(tx-5,525))]: d.line((a,b),fill=S,width=5)
beam=Image.new("RGBA",(W,H),(0,0,0,0)); bd=ImageDraw.Draw(beam)
bd.polygon([(tx+35,290),(520,120),(600,60)],fill=(255,250,210,45)); beam=beam.filter(ImageFilter.GaussianBlur(10)); img.paste(beam,(0,0),beam); d=ImageDraw.Draw(img,"RGBA")
d.ellipse((tx+28,284,tx+42,298),fill=(255,250,215,255))
# grillage + barbelés (gauche)
for x in range(0,520,22):
    d.line((x,440,x,530),fill=(70,72,68,255),width=2)
for k in range(0,90,11):
    d.line((0,440+k,520,440+k),fill=(70,72,68,150),width=1)
for x in range(0,520,6):
    d.arc((x,428,x+12,442),0,360,fill=(90,90,85,255))
# bus abandonné
bx,by=150,470
d.rounded_rectangle((bx,by,bx+230,by+62),8,fill=(70,62,30,255))
for i in range(8): d.rectangle((bx+12+i*26,by+10,bx+32+i*26,by+28),fill=(25,25,22,255))
for wx in (bx+40,bx+190): d.ellipse((wx-15,by+50,wx+15,by+80),fill=(15,15,15,255))
# rôdeurs
random.seed(5)
for zx in [80,420,470,520,600,690,930]:
    zy=530; s=random.uniform(0.8,1.15)
    d.ellipse((zx-6*s,zy-62*s,zx+6*s,zy-50*s),fill=S)
    d.polygon([(zx-8*s,zy-50*s),(zx+8*s,zy-50*s),(zx+6*s,zy-22*s),(zx-6*s,zy-22*s)],fill=S)
    d.line((zx-4*s,zy-22*s,zx-8*s,zy),fill=S,width=int(4*s)); d.line((zx+4*s,zy-22*s,zx+6*s,zy),fill=S,width=int(4*s))
    d.line((zx+6*s,zy-46*s,zx+22*s,zy-40*s),fill=S,width=int(3*s)); d.line((zx-6*s,zy-46*s,zx+16*s,zy-36*s),fill=S,width=int(3*s))
# vignette + teinte
vig=Image.new("L",(W,H),0); v=ImageDraw.Draw(vig)
for i in range(60): v.rectangle((i*4,i*3,W-i*4,H-i*3),fill=int(i*4.2))
vig=vig.filter(ImageFilter.GaussianBlur(30))
img=Image.composite(img,Image.new("RGB",(W,H),(6,8,8)),vig)
img.save("/home/claude/repo-citizenlauncher/assets/apocalypse.png",optimize=True)
