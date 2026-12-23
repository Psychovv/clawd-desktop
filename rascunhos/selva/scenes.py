from art import *
import sys,math
rng=np.random.default_rng(5); ease=lambda t: t*t*(3-2*t)
def cl(x,y,w,h,dx): MAP[y:y+h,x:x+w]=MAP[y:y+h,x+dx:x+dx+w].copy()
cl(411,449,28,21,-36); cl(445,461,13,9,36); cl(386,552,52,40,72); cl(588,572,28,20,-72)
cl(560+216,540,0,0,0)
r_,g_,b_=MAP[...,0],MAP[...,1],MAP[...,2]; mx=MAP.max(2)
contour=np.full(2400,470)
for x in range(560,1000):
    c=MAP[430:540,x]; k=np.where(np.abs(c-np.array([70,143,100])).sum(1)<9)[0]; contour[x]=430+(k[0]-3 if len(k) else 50)
Y=np.arange(720)[:,None]; BG=nd.binary_closing(SKY|((g_>150)&(b_>100)),np.ones((3,3)))&(Y<contour[None,:])&~((g_<136)&(g_>105)&(r_<85))
SOLID=(r_>g_+7)&(g_>b_+7)&(mx>50)|((g_>r_+25)&(g_>b_+25)); SOIL=(r_>g_+7)&(g_>b_+7)&(mx>50); SOIL&=nd.uniform_filter(SOIL.astype(float),9)>.4; CLIP=nd.binary_closing(~SOLID,np.ones((3,3)))
VW,VH=400,250
def frame(img,x,y,sh=0):
    x=int(np.clip(x+(rng.integers(-sh,sh+1) if sh else 0),0,2400-VW)); y=int(np.clip(y+(rng.integers(-sh,sh+1) if sh else 0),0,720-VH)); return view(img,x,y,VW,VH,2)
def dust(img,x,y,w,n,col=(0x6b4f30,0x8a6a44)):
    for _ in range(n):
        a,b=int(x+rng.random()*w),int(y+rng.random()*26); img[b:b+2,a:a+2]=hx(col[rng.integers(2)])
STG={5:(17,.12,.38,441),4:(23,.32,.28,428),3:(30,.55,.17,414),2:(38,.8,.07,400),1:(47,1.,0,387)}
def lerp(a,b,t): return tuple(p+(q-p)*t for p,q in zip(a,b))
def rise(img,st,num,op,t,cx=746,drop=0,tongue=0,blink=False):
    r,sp,hz,cy=st; o,a=cobra(r,sp,op,math.sin(t*1.1),num,hz,blink,tongue); h,w=a.shape; X=int(cx-FACE_R[0]*r+math.sin(t*1.7)*r*.10); T=int(cy+drop-FACE_R[2]*r+math.sin(t*2.3)*1.5)
    y0,y1=max(0,T),min(720,T+h); q=a[y0-T:y1-T]&BG[y0:y1,X:X+w]; img[y0:y1,X:X+w][q]=o[y0-T:y1-T][q]
def cobra_gif():
    F_=[]; t=0
    seq=[(5,10),(4,9),(3,9),(2,9),(1,13)]; prev=None
    for n,k in seq:
        for i in range(k):
            t+=.083; im=MAP.copy(); st=STG[n] if prev is None else lerp(STG[prev],STG[n],ease(min(1,(i+1)/5)))
            rise(im,st,n,0,t,tongue=max(0,math.sin(i*1.3)) if i%6>2 else 0,blink=i==6)
            f=frame(im,546,322); label(f,f"cobra gigante em {n} vezes" if n>1 else "cobra gigante nesta vez!",640,24,16,'#ffffff' if n>2 else '#ffe27a' if n>1 or i%4<2 else '#ff5a4a'); F_.append(f)
        prev=n
    for i in range(12):
        t+=.083; im=MAP.copy(); o=min(1,(i+1)/3); rise(im,lerp(STG[1],(52,1.08,0,384),o),0,o*(1 if i%2 else .85),t,drop=0,tongue=.0)
        f=frame(im,546,322,2 if i>1 else 0)
        if i>1:
            a=np.array(f).astype(float); write(a,'SSSS!',640+int(6*math.sin(i*2)),96-i*2,6,0xffe27a); write(a,'SSS',170-int(5*math.sin(i*2)),150-i,4,0xff6a5a); f=Image.fromarray(a.astype(np.uint8))
        F_.append(f)
    for i in range(7):
        t+=.083; im=MAP.copy(); rise(im,(52,1.08-.1*i,0,384),0,.8-.1*i,t,drop=3+i*i*5); F_.append(frame(im,546,322,1))
    path=spline([(2540,640),(2470,652),(2400,661),(2370,660),(2290,652),(2200,645),(2110,638),(2000,634),(1900,636),(1800,645),(1700,646),(1610,657),(1568,662),(1545,676),(1532,705),(1528,760),(1528,900),(1528,1150)])
    vx,vy=2126,653.; H0=45.; sp=15.; state='wait'; bul=None; spit=None; cam=2000.; L=340; land=None
    foot=lambda x: next(y for y in range(int(620),719) if SOLID[y,int(x)])
    vy=foot(vx)+1
    for i in range(112):
        t+=.083; im=MAP.copy(); 
        hd=H0+max(0,i-9)*sp; P=path[min(int(hd),len(path)-1)]
        # os olhos chegando no escuro
        if i<9:
            for s in (-1,1): glowat(im,2366+s*5,655,9,0xffb72e,.4+.07*i); im[653:656,2365+s*5:2367+s*5]=hx(0xfff2a0)
        near=state=='wait' and P[0]-vx<95; op=np.clip((95-(P[0]-vx))/60,0,1) if near else 0
        if state=='wait' and P[0]-vx<20 and i>9: state='in'; bul=6.; F0=i
        if state=='in': op=max(0,1-(i-F0)/3); bul=min(62.,bul+4.)
        if state=='in' and P[0]<1690: state='up'
        if state=='up': bul-=9.; op=np.clip((40-bul)/30,0,1); 
        if state=='up' and bul<=0: state='out'; bul=None; spit=[P[0]-16,P[1]-6,-9.2,-13.5]; F1=i
        if state=='out': op=max(0,1-(i-F1-2)/5)
        g=body(im,path,hd,L,11.5,t,bul,CLIP)
        if g and hd<len(path)-3 and P[1]<728:
            glowat(im,P[0]-8,P[1],34,0x9dff6a,.22); body(im,path,hd,L,11.5,t,bul,CLIP); head(im,g[0],g[1],g[2],15,float(op),max(0,math.sin(i*1.1)) if op==0 else 0,t)
        im[712:]=np.where(CLIP[712:,:,None],MAP[712:],im[712:])
        if state=='wait':
            hop=abs(math.sin(i*.9))*3 if 5<i else 0; blit(im,ORANGE,vx,vy-hop,bar=(0xe07b53,1))
        if spit is not None:
            if land is None:
                spit[0]+=spit[2]; spit[1]+=spit[3]; spit[3]+=1.25
                gx=int(spit[0]); gy=next((y for y in range(540,719) if SOIL[y,gx]),900)
                if spit[3]>0 and spit[1]>=gy: land=(spit[0],gy+1,i)
                blit(im,ORANGE,spit[0],spit[1]+6,rot=(i-F1)//2%4)
                for q in range(5): a,b=int(spit[0]+14+rng.random()*22),int(spit[1]-4+rng.random()*14); im[b:b+2,a:a+2]=hx(0xa8f07a)
            else: blit(im,ORANGE,land[0],land[1],bar=(0xe07b53,.55))
        if 0<i<70: dust(im,cam+30,592,340,3 if i<9 else 5)
        tgt=(1995 if state=='wait' and P[0]>2200 else (spit[0]-200 if spit is not None and land is None else land[0]-190 if land else P[0]-215)); cam+=(tgt-cam)*.3
        f=frame(im,cam,470 if spit is None else 470-max(0,min(60,(655-spit[1])*.6)),1 if i<62 else 0)
        if i<16: label(f,'tem olhos brilhando na gruta...',400,40,17)
        if state=='in' and i-F0<14: label(f,'GLUP!',int((P[0]-cam)*2),250-(i-F0)*3,26,'#a8f07a')
        if land and i-land[2]<22: label(f,'-30',int((land[0]-cam)*2),int((land[1]-470)*2)-30-(i-land[2])*2,20,'#ff6a5a')
        F_.append(f)
        if land and i-land[2]>=20: break
    return F_
def idol_gif():
    F_=[]; wall=MAP.copy(); 
    for yy in (470,480): wall[yy:yy+10,398:452]=MAP[yy-20:yy-10,398+72-18:452+72-18]
    wall[470:490,398:452]=np.where((MAP[430+20:450+20,455:509].max(2)<95)[...,None],MAP[450:470,455:509],hx(0x4e4a3a))
    TORCH=[(x,y) for x,y in ((351,460),(511,460),(341,563),(451,563),(561,563),(621,563))]; t=0
    ped=True; bits=[]; hero=[497.,490.]; bx,by,vy_,ang=351.,380.,0.,0.; ball_on=False; en=[604.,592.,0.,0.,0]; sh=0; gone=False; vx=0.
    eyes=[(380,452),(470,452),(560,465),(420,515),(580,520),(470,575),(660,575)]
    def floor(x,y):
        if x==513 and y<570: return 592
        if y<=500: return 1000 if 502<x<524 else 484 if x>=530 else 470 if ped and 398<x<452 else 490
        return 592
    for i in range(114):
        t+=.083; im=(MAP if ped else wall).copy(); awake=max(0,min(1,(i-28)/6))
        for x,y in TORCH: glowat(im,x,y,20+2*math.sin(i*1.9+x),0xff4a20 if awake else 0xffc060,.4 if awake else .28); 
        if awake:
            for n,(x,y) in enumerate(eyes):
                if i-28>n: 
                    for s in (-1,1): glowat(im,x+s*5,y,7,0xff3020,.6); im[y-1:y+1,x+s*5-2:x+s*5+2]=hx(0xffd0a0)
        # herói
        gx=430
        if i<8: hero[0]-=4.5
        elif i<13: k=(i-8)/5; hero=[461-23*k,490-20*k-14*math.sin(k*3.14)]
        elif i<33: hero=[438,470]
        elif i<38: k=(i-32)/5; hero=[438+44*k,470+20*k-16*math.sin(k*3.14)]
        elif i<43: hero=[hero[0]+7,490]
        elif i<49: hero=[min(hero[0]+1,514),min(592,hero[1]+20)]
        else: hero=[max(400,hero[0]-6),592]
        # o ídolo
        if i<13: 
            for a in range(8):
                an=a*math.pi/4+i*.06; 
                for q in range(16,30,2):
                    X_,Y_=int(425+math.cos(an)*q),int(459+math.sin(an)*q*.9)
                    if 440<Y_<470: im[Y_:Y_+1,X_:X_+2]=hx(0xffe9a0)
            glowat(im,425,459,30,0xffd34d,.35); blit(im,IDOLS,425,470)
        ix,iy=(hero[0]+(425-438)*max(0,1-(i-13)/4),hero[1]-14-min(6,(i-13)*2)) if i>=13 else (0,0)
        if 13<=i<62: glowat(im,ix,iy-10,26,0xffd34d,.4)
        # a pedra
        if i>=31 and not gone:
            ball_on=True
        if ball_on and not gone:
            vy_+=2.2; by+=vy_; f_=floor(bx,by)-15
            if by>=f_ and f_<900:
                if vy_>6: sh=5
                by=f_; vy_=-vy_*.28 if vy_>5 else 0; bx+=.01 if by>560 else 0; vx=min(9.5,vx+.75) if by<500 else min(8.5,max(vx,3)+.6)
            if bx>=509 and by<570: vx=0; bx=513
            bx+=vx; ang+=vx/15
            if ped and bx+13>398 and by>455:
                ped=False; sh=5; by=462; vy_=-6
                for q in range(26): bits.append([400+rng.random()*46,470+rng.random()*18,3+rng.random()*7,-3-rng.random()*7,(0x8b90a6,0xb8bfcf,0x5e6276)[q%3],rng.integers(2,6)])
            if 559<bx<586: by+=math.sin((bx-559)/27*3.14)*4
            if en[4]==0 and bx+14>en[0]-6 and by>540: en[2:5]=[7.5,-11.,1]; sh=4; hit=i
            if bx>672:
                gone=True; sh=6
                for q in range(40): bits.append([672+rng.random()*20-10,565+rng.random()*25,-6+rng.random()*8,-3-rng.random()*7,(0x9a9fb2,0xc9ccd6,0x474b60)[q%3],rng.integers(2,7)])
        if ball_on and not gone:
            ball(im,bx,by,15,ang); 
            if abs(vx)>3 and by>450: dust(im,bx-22,by+2,12,3,(0xa79c7c,0x7d7560))
        for b in bits:
            b[0]+=b[2]; b[1]+=b[3]; b[3]+=1.3; fl=490 if b[1]<500 and not 500<b[0]<526 else 592
            if b[1]>fl-b[5] and b[3]>0: b[1]=fl-b[5]; b[3]*=-.3; b[2]*=.6
            X_,Y_,q=int(b[0]),int(b[1]),b[5]; im[Y_:Y_+q,X_:X_+q]=hx(b[4])
        if en[4]==1:
            en[0]+=en[2]; en[1]+=en[3]; en[3]+=1.6
            if en[0]>686: en[0]=686; en[2]=-2
            if en[1]>=592: en[1]=592; en[4]=2
        blit(im,GREEN,en[0],en[1],rot=(i//2%4) if en[4]==1 else 0,flip=True,bar=(0x4fd08a,1 if en[4]==0 else .55) if en[4]!=1 else None)
        hop=(i%2) if (i<8 or i>=38) else 0; blit(im,ORANGE,hero[0],hero[1]-hop,bar=None if 13<=i<62 else (0xe07b53,1))
        if 13<=i<62: blit(im,IDOLS,ix,iy)
        if awake and i<64: dust(im,330,432,330,4,(0xa79c7c,0x7d7560))
        cx,cy=(300,396) if i<40 else (300+min(1,(i-40)/14)*26,396+min(1,(i-40)/14)*26)
        f=frame(im,cx,cy,min(3,sh) if sh else (1 if awake and i<60 else 0)); sh=max(0,sh-1)
        if 15<=i<28: label(f,'Ídolo de ouro!',int((438-cx)*2),58,24)
        if 29<=i<42: label(f,'o templo acordou...',400,46,22,'#ff6a4a')
        if 62<=i<82: label(f,'dano em dobro!',int((hero[0]-cx)*2),int((hero[1]-cy)*2)-60-(i-62),17)
        if en[4] and i-hit<18: label(f,'-35',int((en[0]-cx)*2),int((en[1]-cy)*2)-60-(i-hit),20,'#ff6a5a')
        F_.append(f)
    return F_
def save(n,fr):
    q=[f.quantize(128,dither=Image.Dither.NONE) for f in fr]; q[0].save(n,save_all=True,append_images=q[1:],duration=83,loop=0,optimize=True); import os; print(n,len(fr),os.path.getsize(n)/1e6)
    k=np.linspace(0,len(fr)-1,20).astype(int); o=Image.new('RGB',(4*400,5*250)); [o.paste(fr[j].resize((400,250)),(a%4*400,a//4*250)) for a,j in enumerate(k)]; o.save(n[:-4]+'_s.png')
if __name__=='__main__':
    save({'c':'cobra.gif','i':'idolo.gif'}[sys.argv[1]],{'c':cobra_gif,'i':idol_gif}[sys.argv[1]]())
