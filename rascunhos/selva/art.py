import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage as nd
B=np.array([[0,8,2,10],[12,4,14,6],[3,11,1,9],[15,7,13,5]])/16+1/32
def bayer(x,y): return B[y%4,x%4]
def hx(c): return np.array([(c>>16)&255,(c>>8)&255,c&255],float)
def speck(a,b):
    h=(np.asarray(a).astype(np.uint32)*np.uint32(0x9e3779b1))^(np.asarray(b).astype(np.uint32)*np.uint32(0x27d4eb2f)); h=(h^(h>>np.uint32(15)))*np.uint32(0x2c1b3c6d); return (h>>np.uint32(7))
MAP=np.array(Image.open('map.png').convert('RGB')).astype(float)
def patch(x,y,w,h,dx): MAP[y:y+h,x:x+w]=MAP[y:y+h,x+dx:x+dx+w]
def grab(x,y,w,h):
    a=MAP[y:y+h,x:x+w]; m=a.max(2)>78; m=nd.binary_fill_holes(m); lab,n=nd.label(m,np.ones((3,3)));
    k=np.argmax(nd.sum(m,lab,range(1,n+1)))+1; m=lab==k; ys,xs=np.where(m); s=np.s_[ys.min():ys.max()+1,xs.min():xs.max()+1]; return a[s].copy(),m[s]
ORANGE=grab(2112,643,26,15); GREEN=grab(1696,643,26,15)
# sprites no fundo escuro das grutas
# tira os Clawds, a mira, a pedra velha e o ídolo velho do rascunho
patch(1690,636,42,21,44); patch(2108,636,36,21,40)
def temple(x,y,w,h):   # parede do templo por dentro, tijolo a tijolo (mesma conta do rascunho, copiada dali)
    src=MAP[573:593,262+0:262+0]; 
def clone(x,y,w,h,sx): MAP[y:y+h,x:x+w]=MAP[y:y+h,sx:sx+w].copy()
FACE_R=(2.6,2.6,1.15,3.6)
GOLD=[hx(0xfff3b0),hx(0xffd34d),hx(0xe8a020),hx(0xa8640e),hx(0x5a3208)]
# ---------------------------------------------------------------- cobra de frente
DG={'1':"00100 01100 00100 00100 00100 00100 01110",'2':"01110 10001 00001 00110 01000 10000 11111",'3':"11110 00001 00001 01110 00001 00001 11110",'4':"00010 00110 01010 10010 11111 00010 00010",'5':"11111 10000 11110 00001 00001 10001 01110",'S':"01111 10000 10000 01110 00001 00001 11110",'!':"00100 00100 00100 00100 00100 00000 00100"}
def write(img,s,cx,cy,px,col,edge=0x14100a):
    w=(len(s)*6-1)*px; X=int(cx-w/2); Y=int(cy-3.5*px)
    for g,c in ((max(1,px//2),hx(edge)),(0,hx(col))):
        for n,ch in enumerate(s):
            for r,row in enumerate(DG[ch].split()):
                for b,v in enumerate(row):
                    if v=='1':
                        x0=X+(n*6+b)*px; y0=Y+r*px; img[max(0,y0-g):max(0,y0+px+g),max(0,x0-g):max(0,x0+px+g)]=c
def ov(u,v,x,y,rx,ry): return ((u-x)/rx)**2+((v-y)/ry)**2<=1
SKIN=[hx(0x8fe06a),hx(0x4fb85a),hx(0x2c8a50),hx(0x195a3c)]
HOOD=[hx(0x6a3f8e),hx(0x4b2a6e),hx(0x331a50)]
CREAM=[hx(0xfff0bd),hx(0xe6c880),hx(0xb48d4e)]
def shade(pal,k,g):
    k=np.clip(k,0,.999)*(len(pal)-1)+ (g-.5)*.9; i=np.clip(np.round(k),0,len(pal)-1).astype(int); return np.array(pal)[i]
def cobra(r,spread,openm,look,num,haze,blink=False,tongue=0.,HAZE=0x5f9f8a):
    L,R,T,Bo=FACE_R; w,h=int((L+R)*r),int((T+Bo)*r); y,x=np.mgrid[0:h,0:w]; u=(x+.5)/r-L; v=(y+.5)/r-T; g=bayer(x,y)
    out=np.zeros((h,w,3)); a=np.zeros((h,w),bool); glow=np.zeros((h,w),bool)
    def put(m,c,gl=False):
        out[m]=c[m] if getattr(c,'ndim',1)==3 else c; a[m]=True; glow[m]=gl
    # corpo e capelo
    hood=1.72*spread*np.exp(-np.abs((v-.95)/np.where(v<.95,.86,1.3))**2.6)
    wd=.62+hood+.10*np.clip(v-1.6,0,3)+np.where(v<-.1,-5,0)
    k=np.abs(u)/np.maximum(wd,.01); m=(k<=1)&(wd>.1)
    sc=(np.floor(v*9)+np.floor(u*9+np.floor(v*9)%2*.5))%2
    put(m,shade(SKIN,.35+k*.55+.12*sc-.1*(u<0),g))
    inner=m&(k<.86)&(hood>.12)
    put(inner,shade(HOOD,.25+.6*(1-k)+.1*sc,g))
    edge=m&(k>=.8)&(k<.87)&(hood>.2); put(edge,hx(0xf2c53d))
    # olhos falsos no capelo
    for s in (-1,1):
        cx=s*1.32*spread; 
        if spread>.55:
            put(inner&ov(u,v,cx,.86,.36,.46),hx(0xf2c53d)); put(inner&ov(u,v,cx,.86,.27,.36),hx(0x1a0c22)); put(inner&ov(u,v,cx-.05*s,.76,.1,.13),hx(0xd9442f))
    belly=m&(np.abs(u)<.5+.1*np.clip(v-1.5,0,2)); band=(v*5.2+.35*np.cos(u*3))%1
    put(belly,np.where((band<.16)[...,None],CREAM[2],shade(CREAM,.1+np.abs(u)*1.1+.15*(u>0),g)))
    out[m&(k>.965)]=hx(0x0f2a22)
    # cabeça: larga em cima, focinho embaixo
    drop=.28*openm
    jaw=ov(u,v,0,.46+drop,.56,.34)&(v>.3); put(jaw,shade(SKIN,.5+np.abs(u)*.5,g)); put(jaw&(v>.58+drop)&(np.abs(u)<.4),shade(CREAM,.4+np.abs(u),g))
    if openm>.05:
        mo=ov(u,v,0,.42+drop*.6,.47,.16+.36*openm)&(v>.2); put(mo,hx(0x4a0f1c)); put(mo&ov(u,v,0,.62+drop,.3,.2),hx(0xc2415a))
    hw=np.interp(v,[-.86,-.7,-.3,.05,.3,.46],[.28,.66,.94,.86,.62,.4]); head=(v>-.86)&(v<.46-.16*openm)&(np.abs(u)<hw)
    q=np.abs(u)/np.maximum(hw,.01)
    put(head,shade(SKIN,.12+.45*q+.25*(v+.6)+.12*sc*(v<-.1),g)); out[head&(q>.93)]=hx(0x195a3c)
    for s in (-1,1): # riscos da testa
        put(head&(np.abs(u-s*(.12+.25*(-v)))<.055)&(v<-.28)&(v>-.78),hx(0x331a50))
    put(head&(np.abs(u)<.09-.1*(v+.8)*.0)&(v<-.4)&(v>-.8),hx(0xf2c53d))
    for s in (-1,1): put(ov(u,v,s*.15,.2,.055,.04),hx(0x0f2a22))
    if openm<=.05: put(head&(np.abs(v-(.33+.09*np.cos(u*7)))<.035)&(np.abs(u)<.56),hx(0x0f2a22))
    else:
        for s in (-1,1):
            t=(v-(.3-.16*openm+.0))/(.5*max(openm,.4)); f=(t>0)&(t<1)&(np.abs(u-s*(.3-.03*t))<.085*(1-t)); put(f,hx(0xfffbe8))
    if tongue>0:
        t=(v-.36-drop)/(.95*tongue); f=(t>0)&(t<1); mid=.05*np.sin(t*7); put(f&(t<.68)&(np.abs(u-mid)<.05),hx(0xe0344a))
        for s in (-1,1): put(f&(t>=.66)&(np.abs(u-mid-s*(t-.66)*.55)<.04),hx(0xe0344a))
    for s in (-1,1):
        e=ov(u,v,s*.5,-.1,.29,.23); put(e,hx(0x140a12))
        lid=.0 if blink else 1.
        if lid:
            i=ov(u,v,s*.5,-.08,.225,.18)&(v>-.27+.32*(.75-np.abs(u))); c=np.where((ov(u,v,s*.5,-.07,.12,.12))[...,None],hx(0xfff2a0),hx(0xffa51e)); put(i,c,True)
            put(i&(np.abs(u-s*.5-look*.07)<.034),hx(0x140a12))
        br=(np.abs(v-(-.36+.42*(.52-np.abs(u-0))*1.0+.0))<.075)&(np.abs(u-s*.48)<.36); put(br&head,hx(0x0f2a22))
    if num:
        cy=int((1.36+T)*r); write(out,str(num),int(L*r),cy,max(2,int(r*.15)),0xffe27a,0x2a1206); 
        pad=max(1,int(r*.17)//2)
        a|=False
    hz=hx(HAZE); f=np.where(glow,haze*.25,haze)[...,None]; out=out*(1-f)+hz*f
    return out,a
# ---------------------------------------------------------------- cobra de lado
def spline(P,step=1.):
    P=np.array(P,float); P=np.vstack([2*P[0]-P[1],P,2*P[-1]-P[-2]]); o=[]
    for i in range(1,len(P)-2):
        n=int(np.hypot(*(P[i+1]-P[i]))); t=np.linspace(0,1,max(n*2,2),endpoint=False)[:,None]
        o.append(.5*((2*P[i])+(-P[i-1]+P[i+1])*t+(2*P[i-1]-5*P[i]+4*P[i+1]-P[i+2])*t*t+(-P[i-1]+3*P[i]-3*P[i+1]+P[i+2])*t**3))
    o=np.vstack(o); d=np.r_[0,np.cumsum(np.hypot(*np.diff(o,axis=0).T))]; s=np.arange(0,d[-1],step); return np.c_[np.interp(s,d,o[:,0]),np.interp(s,d,o[:,1])]
def body(img,path,head,length,rad,t,bulge=None,clip=None):
    "corpo de head-length até head (posições em path); devolve a cabeça (x,y,dx,dy)"
    a=max(0,int(head-length)); b=min(len(path)-1,int(head)); 
    if b-a<4: return None
    idx=np.arange(a,b); P=path[idx].copy(); D=np.gradient(path,axis=0)[idx]; D/=np.maximum(np.hypot(*D.T),1e-6)[:,None]; N=np.c_[-D[:,1],D[:,0]]
    side=np.where(D[:,0]<0,-1.,1.); N*=side[:,None]   # N aponta para baixo (barriga)
    s=idx.astype(float); back=head-s
    amp=3.2*np.clip(back/50,0,1); P+=N*(np.sin(s*.055+t*3)*amp)[:,None]
    r=rad*np.clip((length-back)/ (length*.45),0.12,1)**.8
    r=np.where(back<34,r*(1+.22*np.exp(-((back-22)/12)**2)),r)       # o capelo fechado
    if bulge is not None: r=r*(1+.62*np.exp(-((back-bulge)/13)**2))
    x0,y0=np.floor(P.min(0)-rad*2).astype(int); x1,y1=np.ceil(P.max(0)+rad*2).astype(int); H,W=img.shape[:2]
    x0,y0,x1,y1=max(x0,0),max(y0,0),min(x1,W),min(y1,H)
    if x1<=x0 or y1<=y0: return None
    yy,xx=np.mgrid[y0:y1,x0:x1]; best=np.full(yy.shape,9e9); bi=np.zeros(yy.shape,int)
    from scipy.spatial import cKDTree
    d,bi=cKDTree(P).query(np.c_[xx.ravel()+.5,yy.ravel()+.5]); d=d.reshape(yy.shape); bi=bi.reshape(yy.shape)
    n=((xx+.5-P[bi,0])*N[bi,0]+(yy+.5-P[bi,1])*N[bi,1]); R=r[bi]; k=n/R; m=(d<=R)&(np.abs(k)<=1.02); S=s[bi]; g=bayer(xx,yy)
    if clip is not None: m&=clip[y0:y1,x0:x1]
    sc=(np.floor(S/3)+np.floor((n+99)/3))%2
    c=shade(SKIN,.42+k*.3+.13*sc,g)
    z=np.abs((S%30)-15)/15; q=z+np.abs(k+.18)*1.05
    c=np.where((q<1.0)[...,None],hx(0xf2c53d),c); c=np.where((q<.8)[...,None],shade(HOOD,.35+.4*sc+.3*k,g),c)
    bel=k>.42; c=np.where(bel[...,None],np.where((S%6<1.2)[...,None],CREAM[2],shade(CREAM,(k-.3)*.9,g)),c)
    c=np.where((d>R-1.25)[...,None],hx(0x0f2a22),c)
    v=img[y0:y1,x0:x1]; v[m]=c[m]
    return P[-1],D[-1],side[-1]
def head(img,at,D,side,size,openm,tongue,t):
    x0,y0=(int(at[0]-size*2.6),int(at[1]-size*2.6)); n=int(size*5.2); H,W=img.shape[:2]
    yy,xx=np.mgrid[max(0,y0):min(H,y0+n),max(0,x0):min(W,x0+n)]; dx,dy=xx+.5-at[0],yy+.5-at[1]
    A=(dx*D[0]+dy*D[1])/size; Bv=-(dx*-D[1]*side+dy*D[0]*side)/size; g=bayer(xx,yy)    # A: para a frente, Bv: para cima
    out=np.zeros(xx.shape+(3,)); al=np.zeros(xx.shape,bool)
    def rot(th): c,s=np.cos(th),np.sin(th); a=A+.5; return a*c+Bv*s-.5, -a*s+Bv*c
    def put(m,c): out[m]=c[m] if getattr(c,'ndim',1)==3 else c; al[m]=True
    ua,ub=rot(.62*openm); la,lb=rot(-.62*openm)
    if openm>.1:
        put((la>-.6)&(lb>-.1)&(ub<.12)&(A<.85+.3*openm)&(np.hypot(A+.5,Bv)<1.75),hx(0x4a0f1c))
        put((np.hypot(A+.2,Bv+.1)<.55)&(np.abs(Bv+.12)<.2),hx(0xc2415a))
    lo=(la>-.75)&(la<1.45)&(lb<.02)&(lb>-.52*np.sqrt(np.clip(1-((la-.15)/1.32)**2,0,1))); put(lo,shade(CREAM,.2-lb*1.2,g)); put(lo&(lb>-.12),hx(0x2c8a50))
    top=.95*np.sqrt(np.clip(1-((ua-.05)/1.62)**2,0,1))*np.interp(ua,[-1,.3,1.6],[1,1,.72]); up=(ua>-.95)&(ua<1.66)&(ub>-.04)&(ub<top)
    sc=(np.floor(ua*5)+np.floor(ub*5))%2
    put(up,shade(SKIN,.62-ub*.6+.12*sc*(ua<.4),g)); put(up&(ub>top-.13),hx(0x8fe06a)); 
    put(up&(np.abs(ub-(.36-.22*(ua+.4)))<.09)&(ua<.2),hx(0x331a50))
    put(up&(ub<.07),hx(0x0f2a22))
    ed=lambda m: m&~nd.binary_erosion(m); 
    if openm>.1:
        for f,l in ((1.2,.62),(.85,.3)):
            tt=-ub/l; put((tt>0)&(tt<1)&(np.abs(ua-f+.12*tt)<.13*(1-tt)+.02),hx(0xfffbe8))
        tt=lb/.26; put((tt>0)&(tt<1)&(np.abs(la-1.15)<.09*(1-tt)+.02),hx(0xfffbe8))
    if tongue>0:
        ta=(A-1.2+.9*(openm>.1))/(1.1*tongue+.9*(openm>.1)); mid=-.08+.1*np.sin(ta*5+t*14); f=(ta>0)&(ta<1); put(f&(ta<.7)&(np.abs(Bv-mid)<.05),hx(0xe0344a)); [put(f&(ta>=.68)&(np.abs(Bv-mid-s*(ta-.68)*.7)<.05),hx(0xe0344a)) for s in(-1,1)]
    put(ov(ua,ub,.32,.5,.3,.26),hx(0x140a12)); e=ov(ua,ub,.34,.49,.23,.2)&(ub<.66-.18*(ua-.3)); put(e,hx(0xffb72e)); put(e&ov(ua,ub,.36,.5,.12,.12),hx(0xfff2a0)); put(e&(np.abs(ua-.37)<.045),hx(0x140a12))
    put(ov(ua,ub,1.36,.36,.07,.06),hx(0x0f2a22))
    o=ed(nd.binary_fill_holes(al)); keep=np.all(out==hx(0xe0344a),axis=2)|np.all(out==hx(0xfffbe8),axis=2); out[o&~keep]=hx(0x0f2a22)
    v=img[yy[0,0]:yy[-1,0]+1,xx[0,0]:xx[0,-1]+1] if xx.size else None
    if v is not None: v[al]=out[al]
def glowat(img,x,y,r,col,p):
    H,W=img.shape[:2]; x0,x1,y0,y1=max(0,int(x-r)),min(W,int(x+r)),max(0,int(y-r)),min(H,int(y+r))
    if x1<=x0 or y1<=y0: return
    yy,xx=np.mgrid[y0:y1,x0:x1]; k=np.clip(1-np.hypot(xx-x,yy-y)/r,0,1); k=np.floor((k*p)*8+bayer(xx,yy))/8; img[y0:y1,x0:x1]+= (hx(col)-img[y0:y1,x0:x1])*np.clip(k,0,1)[...,None]
def blit(img,spr,x,y,flip=False,rot=0,bar=None):
    "x = meio, y = pés"
    c,m=spr
    if flip: c,m=c[:,::-1],m[:,::-1]
    if rot: c,m=np.rot90(c,rot),np.rot90(m,rot)
    h,w=m.shape; X,Y=int(round(x-w/2)),int(round(y-h)); H,W=img.shape[:2]
    a0,b0=max(0,-Y),max(0,-X); a1,b1=min(h,H-Y),min(w,W-X)
    if a1>a0 and b1>b0: v=img[Y+a0:Y+a1,X+b0:X+b1]; q=m[a0:a1,b0:b1]; v[q]=c[a0:a1,b0:b1][q]
    if bar: img[Y-6:Y-2,int(x)-9:int(x)+9]=hx(0x140f1e); img[Y-5:Y-3,int(x)-8:int(x)-8+int(16*bar[1])]=hx(bar[0])
# ---------------------------------------------------------------- ídolo e pedra
IDOL="""
......R...Y...R......
.....GRG.YRY.GRG.....
..B..GRG.YRY.GRG..B..
.BTB.GGG.YYY.GGG.BTB.
.BTB..GYYYYYYYG..BTB.
..BB.yYYYYYYYYYo.BB..
...yyYYYYYYYYYYYoo...
...yhhhhhhhhhhhhho...
...oDTDRDTDRDTDRDo...
...YYYYYYYYYYYYYYo...
.O.YWkkYYYYYYYkkYo.O.
OYoYkrrkYYYYYkrrkooYO
OYoYkrrkYYoYYkrrkooYO
.O.YYkkYYoooYYkkYo.O.
...YYYYYYYYYYYYYoo...
...YyDkDkDkDkDkDoo...
...YYDkDkDkDkDkDoo...
...oYYYYYYYYYYYooo...
...oooooooooooooDD...
...Yo.Yo.....Yo.oD...
...Yo.Yo.....Yo.oD...
..DDDDDDDDDDDDDDDDD..
""".strip().split('\n')
IP={'Y':0xffd34d,'y':0xfff3b0,'h':0xfff3b0,'o':0xe8a020,'O':0xa8640e,'D':0x7a4a0c,'k':0x3a1c06,'r':0xff3b30,'R':0xe0483e,'G':0x35ab9c,'B':0x2c6fa8,'T':0x4ad0c0,'W':0xffffff}
_i=np.zeros((len(IDOL),21,3)); _m=np.zeros((len(IDOL),21),bool)
for y,l in enumerate(IDOL):
    for x,ch in enumerate(l):
        if ch!='.': _i[y,x]=hx(IP[ch]); _m[y,x]=True
IDOLS=(_i,_m)
def ball(img,cx,cy,r,ang,angry=1.):
    x0,y0=int(cx-r-2),int(cy-r-2); n=int(2*r+4); H,W=img.shape[:2]; yy,xx=np.mgrid[max(0,y0):min(H,y0+n),max(0,x0):min(W,x0+n)]
    if not xx.size: return
    dx,dy=(xx+.5-cx)/r,(yy+.5-cy)/r; c,s=np.cos(ang),np.sin(ang); u,v=dx*c+dy*s,-dx*s+dy*c; d=np.hypot(dx,dy); g=bayer(xx,yy); m=d<=1
    P=[hx(0xc9ccd6),hx(0x9a9fb2),hx(0x70758a),hx(0x474b60)]; k=.42+.35*(dx+dy)*.7+.25*d**3+(speck(np.floor(u*r/2)+50,np.floor(v*r/2)+50)%7==0)*.18
    o=shade(P,k,g); dk=hx(0x2b2d3c); ring=(d>.8)&(d<.88); o[ring]=hx(0x5a5e74)
    for q in (-1,1):
        o[ov(u,v,q*.36,-.16,.24,.2)&(v>-.36+.45*(.6-np.abs(u)))]=dk; o[ov(u,v,q*.36,-.1,.12,.1)]=hx(0xff5a30)
        o[(np.abs(v-(-.42+.4*(.5-np.abs(u))))<.07)&(np.abs(u-q*.36)<.3)]=dk
    mo=(np.abs(u)<.5)&(v>.24)&(v<.58); o[mo]=dk; o[mo&(v<.4)&((u*7+.5)%1<.55)]=P[0]; o[mo&(v>.44)&((u*7)%1<.55)]=P[0]
    o[(np.abs(u)<.08)&(v>-.1)&(v<.16)]=hx(0x5a5e74); o[(d>.94)]=dk
    w=img[yy[0,0]:yy[-1,0]+1,xx[0,0]:xx[0,-1]+1]; w[m]=o[m]
F=lambda s: ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf',s)
def view(img,x,y,w,h,s): return Image.fromarray(np.clip(img[y:y+h,x:x+w],0,255).astype(np.uint8)).resize((w*s,h*s),0)
def label(im,t,x,y,size=15,col='#ffe27a'): ImageDraw.Draw(im).text((x,y),t,font=F(size),fill=col,stroke_width=2,stroke_fill='#140f1e',anchor='mm')
# fundo: o que fica atrás de tudo (céu e morros)
r_,g_,b_=MAP[...,0],MAP[...,1],MAP[...,2]
SKY=(g_>r_+14)&(b_>r_+4)&(b_<=g_+2)&~((r_<95)&(b_<100)&(b_<r_+14))
SKY|=(MAP.min(2)>205)&(np.arange(720)[:,None]<140)
SKY[:, :]=nd.binary_opening(SKY,np.ones((2,2)))
