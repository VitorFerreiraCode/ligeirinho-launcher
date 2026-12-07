import json,sys,math,random
random.seed(7)
V={}
def box(x0,x1,y0,y1,z0,z1,col='fur'):
    for x in range(x0,x1):
        for y in range(y0,y1):
            for z in range(z0,z1): V[(x,y,z)]=col
def cat(full=True):
    V.clear()
    if full:
        box(2,14,1,6,4,9)            # corpo
        for x0 in (2,11):
            for y0 in (1,4): box(x0,x0+2,y0,y0+2,0,4)  # pernas
        box(-2,2,3,4,8,9)            # rabo
        box(-3,-2,3,4,8,14)
        box(-3,-1,3,4,14,15)
    box(13,19,0,7,7,13)              # cabeça
    box(16,18,0,2,13,15); box(16,18,5,7,13,15)  # orelhas
    box(19,20,2,5,7,9)               # focinho
# texturas por face: (x,y,z,face) -> cor
TEX={}
def tex():
    TEX.clear()
    for y,c in ((1,'eye'),(2,'pupil'),(4,'pupil'),(5,'eye')):
        for z in (10,11): TEX[(18,y,z,'+x')]=c
    TEX[(19,3,8,'+x')]='nose'
    for y in (0,1,5,6):
        pass
    TEX[(17,1,13,'+x')]='ear'; TEX[(17,5,13,'+x')]='ear'
    TEX[(17,1,14,'+x')]='ear'; TEX[(17,5,14,'+x')]='ear'
PAL={'eye':'#C4B5FD','pupil':'#5B21B6','nose':'#A78BFA','ear':'#7C3AED'}
SHADE={'+z':(0x3B,0x34,0x55),'+x':(0x24,0x1F,0x36),'+y':(0x17,0x13,0x22)}
def col(v,face):
    k=TEX.get((*v,face))
    if k: 
        if face!='+x': return PAL[k]
        return PAL[k]
    r,g,b=SHADE[face]; d=random.choice((-3,0,0,2,4))
    return '#%02X%02X%02X'%tuple(max(0,min(255,c+d)) for c in (r,g,b))
def render(u,label,pad=1.5):
    c=math.cos(math.pi/6)*u; s=math.sin(math.pi/6)*u
    P=lambda x,y,z:((x-y)*c,(x+y)*s-z*u)
    polys=[]
    for v in sorted(V,key=lambda v:(v[0]+v[1]+v[2],v[2])):
        x,y,z=v
        faces=[]
        if (x,y,z+1) not in V: faces.append(('+z',[(x,y,z+1),(x+1,y,z+1),(x+1,y+1,z+1),(x,y+1,z+1)]))
        if (x+1,y,z) not in V: faces.append(('+x',[(x+1,y,z),(x+1,y+1,z),(x+1,y+1,z+1),(x+1,y,z+1)]))
        if (x,y+1,z) not in V: faces.append(('+y',[(x,y+1,z),(x+1,y+1,z),(x+1,y+1,z+1),(x,y+1,z+1)]))
        for f,pts in faces:
            polys.append((col(v,f),[P(*p) for p in pts]))
    xs=[p[0] for _,ps in polys for p in ps]; ys=[p[1] for _,ps in polys for p in ps]
    mx,my=min(xs)-pad*u,min(ys)-pad*u; W=max(xs)-mx+pad*u; H=max(ys)-my+pad*u
    out=[f'<svg role="img" aria-label="{label}" viewBox="0 0 {W:.0f} {H:.0f}" width="{W:.0f}" height="{H:.0f}" style="display:block">']
    for cl,ps in polys:
        d=' '.join(f'{px-mx:.1f},{py-my:.1f}' for px,py in ps)
        out.append(f'<polygon points="{d}" fill="{cl}" stroke="{cl}" stroke-width="0.6" stroke-linejoin="round"></polygon>')
    out.append('</svg>'); return ''.join(out),W,H
tex()
cat(True); big=render(16,'Mascote do Ligeirinho: gato preto em blocos')
cat(True); mid=render(8,'Mascote do Ligeirinho')
cat(False); head=render(16,'Cabeça do mascote',pad=0.6)
cat(False); icon=render(4,'Ícone do Ligeirinho',pad=0.4)
r={k:v[0] for k,v in dict(big=big,mid=mid,head=head,icon=icon).items()}
print({k:(round(v[1]),round(v[2]),len(v[0])) for k,v in dict(big=big,mid=mid,head=head,icon=icon).items()})
json.dump(r,open(sys.argv[1],'w'))
