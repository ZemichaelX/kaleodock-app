# Prototype, runs beside measure.py in the folder that holds the pictures in all/.
# What lies behind, from a second picture without Kaleo's surface there:
# names and icon edges are found in it, and measured in the first.
import sys; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__)))
from measure import *
from PIL import ImageFilter
def behind(path,bare,box,ink):
    a=np.asarray(Image.open(path).convert('RGB').crop(box)).astype(float); y=L(a)
    b=Image.open(bare).convert('RGB').crop((box[0]-12,box[1]-12,box[2]+12,box[3]+12))
    yb=L(np.asarray(b).astype(float)); soft=L(np.asarray(b.filter(ImageFilter.MedianFilter(15))).astype(float))
    c=slice(12,-12); name=(cr(yb,soft)>1.8)[c,c]
    k=np.quantile(y,.98 if ink=='light' else .02); letters=grow(cr(y,k)<1.6,1)
    n=name&~letters; g=~grow(name,2)&~letters
    if n.sum()<6 or g.sum()<20: return dict(name_px=int(n.sum()),stands_out=None)
    p,q=np.median(y[n]),np.median(y[g]); hi=np.quantile(cr(y[n],q),.75)
    return dict(name_px=int(n.sum()),stands_out=round(float(hi),2))
T=[('code-auto-03-app-menu','code-auto-01-start',(152,872,232,892),'dark','Pin to dock over "notes 70": want RED'),
('code-auto-03-app-menu','code-auto-01-start',(152,922,290,942),'dark','Close all 2 windows'),
('code-auto-03-app-menu','code-auto-01-start',(118,749,166,764),'dark','Recent'),
]
for f,b,x,i,n in T: print(f'{n:45}',behind(f'all/{f}.jpg',f'all/{b}.jpg',x,i))

for x,n in [((48,160,155,180),'song title'),((48,181,143,197),'artist'),((48,282,128,299),'date'),((48,312,142,350),'clock'),((48,357,140,374),'Set your city'),((298,57,345,74),'Focus'),((298,282,360,299),'Memory'),((274,420,414,438),'memory line')]:
    f='all/beside-dark-07-widgets-over-icons.jpg'
    print('covered widget text over icons:',n,behind(f,'all/beside-dark-02-desk-windows.jpg',x,'light'),measure(f,x,'light'))
for f,b,x,n in [('desktop-dark-10-wallpaper-changed','beside-light-02-desk-windows',(900,30,1010,52),'Island song'),('desktop-dark-10-wallpaper-changed','beside-light-02-desk-windows',(900,53,995,69),'Island artist')]:
    print(n,behind(f'all/{f}.jpg',f'all/{b}.jpg',x,'light'))
