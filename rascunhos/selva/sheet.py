from scenes import *
W,H=1640,1300; o=Image.new('RGB',(W,H),'#12101c'); d=ImageDraw.Draw(o)
def T(t,x,y,s=20,c='#ffffff'): d.text((x,y),t,font=F(s),fill=c)
T('Cobra gigante: a contagem no fundo',24,18,26,'#ffe27a')
for i,n in enumerate((5,4,3,2,1)):
    im=MAP.copy(); rise(im,STG[n],n,0,1.2+i,tongue=.7 if n in(3,1) else 0); w=(190 if n>2 else 270 if n==2 else 300); 
    xs=[24,24+154*2-14,24+2*154*2-28,24+3*154*2-42,0]
    o.paste(view(im,746-76,336,152,166,2),(24+i*318,60)) if n>1 else o.paste(view(im,746-76,336,152,166,2),(24+i*318,60))
    T(f'faltam {n}' if n>1 else 'nesta vez!',24+i*318+8,398,17)
im=MAP.copy(); rise(im,(52,1.08,0,384),0,1,1.); o.paste(view(im,614,322,264,172,2),(24,440)); T('o bote',32,790,17)
im=np.zeros((172,526,3)); im[:]=hx(0x241b18); g=(speck(*np.mgrid[0:172,0:526]//2)%11==0); im[g]=hx(0x2b211c)
p=spline([(560,60),(470,58),(380,44),(290,52),(200,40),(110,48),(60,46)]); a=body(im,p,len(p)-36,400,13,.4); head(im,a[0],a[1],a[2],17,0,.9,.3)
p=spline([(560,128),(470,130),(380,122),(290,132),(230,126),(180,128)]); a=body(im,p,len(p)-30,430,13,1.4,58); head(im,a[0],a[1],a[2],17,1.,0,.3); blit(im,GREEN,140,138,bar=(0x4fd08a,1))
o.paste(view(im,0,0,526,172,2),(570,440)); T('na gruta: chegando, e com alguém na barriga',578,790,17)
T('Ídolo de ouro: a pirâmide',24,840,26,'#ffe27a')
im=np.zeros((60,40,3)); im[:]=hx(0x4a4636); glowat(im,20,30,28,0xffd34d,.45); blit(im,IDOLS,20,41); im[42:44]=hx(0x8b90a6); o.paste(view(im,0,8,40,40,9),(24,884)); T('o ídolo',32,1250,17)
im=np.zeros((40,140,3)); im[:]=hx(0x4a4636); im[36:]=hx(0xa79c7c); [ball(im,20+k*34,21,15,k*.7) for k in range(3)]; blit(im,ORANGE,122,36); o.paste(view(im,0,0,140,40,9).resize((1224,360),0) if 0 else view(im,0,0,136,40,9),(400,884)); T('a pedra que rola, do lado de um Clawd',408,1250,17)
o.save('sheet.png')
