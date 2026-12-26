# Prototype, needs numpy and Pillow. Paths are those of the pictures of run 51976130912, taken from its log.
# One picture: contrast of a text to what is right beside its letters, at
# its worst spot, and how much stands out behind it ("clutter").
import numpy as np
from PIL import Image
L=lambda a:(lambda c:(np.where(c<=.04045,c/12.92,((c+.055)/1.055)**2.4)@[.2126,.7152,.0722]))(a[...,:3]/255.)
def cr(a,b): return (np.maximum(a,b)+.05)/(np.minimum(a,b)+.05)
def grow(m,n):
    for _ in range(n):
        p=np.pad(m,1); m=p[1:-1,1:-1]|p[:-2,1:-1]|p[2:,1:-1]|p[1:-1,:-2]|p[1:-1,2:]|p[:-2,:-2]|p[2:,2:]|p[:-2,2:]|p[2:,:-2]
    return m
def measure(path,box,ink,win=None):
    a=np.asarray(Image.open(path).convert('RGB').crop(box)).astype(float); y=L(a)
    # ink: the lightest or darkest 4 %
    k=np.quantile(y,.98 if ink=='light' else .02)
    g=lambda v:np.sqrt(v); m0=np.median(y); core=np.abs(g(y)-g(k))<.72*abs(g(m0)-g(k)) if cr(m0,k)>3 else cr(y,k)<1.35
    bg=grow(core,5)&~grow(core,2)
    h=a.shape[0]; win=win or h; res=[]
    for x in range(0,max(1,a.shape[1]-win+1),2):
        b=y[:,x:x+win][bg[:,x:x+win]]
        if b.size<12: continue
        c=cr(b,k); q=np.quantile(b,[.05,.95])
        res.append((np.quantile(c,.1),(q[1]+.05)/(q[0]+.05),x))
    allc=cr(y[bg],k)
    return dict(ink=round(float(k),3),middle=round(float(np.median(allc)),2),worst=round(min(r[0] for r in res),2),clutter=round(max(r[1] for r in res),2))
if __name__=='__main__':
    T=[('desktop-dark-10-wallpaper-changed',(900,30,1010,52),'light','Island closed, song: want RED'),
    ('desktop-dark-10-wallpaper-changed',(900,53,995,69),'light','Island closed, artist: want RED'),
    ('code-auto-03-app-menu',(152,872,232,892),'dark','Pin to dock: want RED'),
    ('code-auto-03-app-menu',(152,832,244,850),'dark','New window'),
    ('code-auto-03-app-menu',(152,780,197,798),'dark','Notes'),
    ('code-auto-03-app-menu',(1478,280,1640,300),'light','widget: Saturday December 26: want GREEN'),
    ('code-auto-03-app-menu',(1670,336,1760,353),'light','widget: Set your city: want GREEN'),
    ('code-auto-03-app-menu',(1668,93,1870,111),'light','widget: Memory: want GREEN'),
    ('code-auto-03-app-menu',(1010,1006,1058,1027),'light','dock tile 25%'),
    ('code-auto-03-app-menu',(1512,1006,1580,1027),'light','dock Ethernet'),
    ('beside-light-05-desk-kaleo-dock-away',(1480,157,1590,178),'dark','widget: Kaleo song 7: want GREEN'),
    ('beside-light-05-desk-kaleo-dock-away',(1480,180,1572,197),'dark','widget: Kaleo artist 7: want GREEN'),
    ('beside-light-05-desk-kaleo-dock-away',(1704,420,1842,437),'dark','widget: 25% of 16 GB: want GREEN'),
    ('beside-light-05-desk-kaleo-dock-away',(1730,55,1774,73),'dark','widget: Focus: want GREEN')]
    for f,b,i,n in T: print(f'{n:45}',measure(f'all/{f}.jpg',b,i))
    # the patch: share of glass over the bare desktop, from two pictures
    A=np.asarray(Image.open('all/beside-light-05-desk-kaleo-dock-away.jpg').convert('RGB')).astype(float)
    B=np.asarray(Image.open('all/beside-light-01-wallpaper-alone.jpg').convert('RGB')).astype(float)
    P=np.array([248,246,241.])  # the glass's own light colour
    def share(x,y,n=5):
        a=A[y:y+n,x:x+n].mean((0,1)); b=B[y:y+n,x:x+n].mean((0,1)); return round(float(((a-b)@(P-b))/((P-b)@(P-b))),2),a.round(),b.round()
    for n,x,y in [('beside the text, NowPlaying',1650,160),('Clock',1590,305),('open glass Clock',1640,430),('open glass Focus',1870,250-40),('open glass Memory',1850,300)]: print(n,share(x,y))
