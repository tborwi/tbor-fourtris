"""Whole head, background removed (rembg isnet), SNES palette. B = head box (hair top..chin) in 200px thumb coords."""
import os, json
from PIL import Image, ImageEnhance, ImageFilter, ImageDraw, ImageChops
from rembg import remove, new_session
D=os.environ.get('FACES_DIR','faces')+'/'
B={1:(100,75,150),2:(100,72,135),3:(100,95,160),4:(90,100,165),5:(68,90,150),6:(68,92,165),7:(95,100,170),
8:(80,100,170),9:(90,100,170),10:(90,80,150),11:(75,100,175),12:(90,100,170),13:(70,100,180),14:(80,92,165),15:(95,97,170)}
# chin line as a fraction of the head box from its top (cut the neck/body below it)
CHIN={1:0.97,2:0.97,3:0.97,4:0.95,5:0.9,6:0.97,7:0.97,8:1.0,9:0.98,10:1.05,11:1.0,12:0.97,13:0.97,14:0.97,15:1.0}
WIDE={10:0.7,15:0.65,5:0.5}
TOP={13:0.3,14:0.15}
ses=new_session('isnet-general-use')
def head(n):
    cx,cy,s=B[n]
    im=Image.open(D+f'hi2/p{n:02d}.jpg').convert('RGB'); w,h=im.size; k=1/min(200/w,200/h)
    m=0.35  # margin so hair isn't clipped
    box=[int((cx-s/2-m*s)*k),int((cy-s/2-m*s)*k),int((cx+s/2+m*s)*k),int((cy+s/2+m*s)*k)]
    c=im.crop(box)
    a=remove(c,session=ses,post_process_mask=True).split()[3]
    # cut below the chin
    chin=int(((cy-s/2+CHIN[n]*s)*k)-box[1])
    a.paste(0,(0,max(0,chin),a.width,a.height))
    # keep only a head-shaped region: ellipse over the head box (a bit wider/taller for hair), never below the chin
    e=Image.new('L',a.size,0); ox,oy=(cx-s/2-m*s)*k,(cy-s/2-m*s)*k; W,T=WIDE.get(n,0.56),TOP.get(n,0.12)
    ImageDraw.Draw(e).ellipse(((cx-W*s)*k-ox,(cy-s/2-T*s)*k-oy,(cx+W*s)*k-ox,(cy-s/2+CHIN[n]*s+0.02*s)*k-oy),fill=255)
    a=ImageChops.multiply(a,e)
    bb=a.point(lambda v:255 if v>100 else 0).getbbox()
    side=max(bb[2]-bb[0],bb[3]-bb[1]); mx=(bb[0]+bb[2])//2; my=(bb[1]+bb[3])//2
    sq=(mx-side//2,my-side//2,mx-side//2+side,my-side//2+side)
    return c.crop(sq), a.crop(sq)
out={}; prev=Image.new('RGB',(5*150,3*150),(40,25,70))
cache={}
for n in B:
    c,a=head(n)
    for N in (32,16):
        cc=c.resize((N*8,N*8),Image.LANCZOS).filter(ImageFilter.MedianFilter(5))
        cc=ImageEnhance.Color(cc).enhance(1.3); cc=ImageEnhance.Contrast(cc).enhance(1.25)
        cc=cc.resize((N,N),Image.LANCZOS)
        aa=a.resize((N,N),Image.BOX).point(lambda v:255 if v>110 else 0)
        q=cc.quantize(15,method=Image.Quantize.MEDIANCUT,kmeans=3,dither=Image.Dither.NONE).convert('RGB').point(lambda v:(v>>3)*255//31)
        out.setdefault(n,{})[N]=[list(p) if t else None for p,t in zip(q.getdata(),aa.getdata())]
        if N==32: prev.paste(q.resize((128,128),Image.NEAREST),(((n-1)%5)*150+4,((n-1)//5)*150+4),aa.resize((128,128),Image.NEAREST))
        else: prev.paste(q.resize((32,32),Image.NEAREST),(((n-1)%5)*150+112,((n-1)//5)*150+112),aa.resize((32,32),Image.NEAREST))
json.dump(out,open(D+'faces.json','w')); prev.save(D+'preview5.png')
