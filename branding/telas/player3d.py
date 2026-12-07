import json,sys,math,random,re
random.seed(11)
V={}
def box(x0,x1,y0,y1,z0,z1,m):
    for x in range(x0,x1):
        for y in range(y0,y1):
            for z in range(z0,z1): V[(x,y,z)]=m
SH={'mann':{'+z':(0x55,0x50,0x6E),'+x':(0x3D,0x38,0x54),'+y':(0x2B,0x27,0x3E)},
    'cape':{'+z':(0xA7,0x7B,0xFF),'+x':(0x7C,0x3A,0xED),'+y':(0x5B,0x21,0xB6)}}
def col(v,f):
    m=V[v]
    if m=='cape' and f=='+x':
        x,y,z=v
        if (y+z)%6 in (0,1) and z<20: return '#C4B5FD' if (y+z)%6==0 else '#A78BFA'
    r,g,b=SH[m][f]; d=random.choice((-3,0,0,2,3))
    return '#%02X%02X%02X'%tuple(max(0,min(255,c+d)) for c in (r,g,b))
# de costas para o observador (olha para -x); capa no +x
box(0,4,4,8,0,12,'mann'); box(0,4,8,12,0,12,'mann')
box(0,4,4,12,12,24,'mann')
box(0,4,0,4,12,24,'mann'); box(0,4,12,16,12,24,'mann')
box(-2,6,4,12,24,32,'mann')
box(4,5,4,12,6,23,'cape')
u=8; c=math.cos(math.pi/6)*u; s=math.sin(math.pi/6)*u
P=lambda x,y,z:((x-y)*c,(x+y)*s-z*u)
polys=[]
for v in sorted(V,key=lambda v:(v[0]+v[1]+v[2],v[2])):
    x,y,z=v
    for f,pts,nb in (('+z',[(x,y,z+1),(x+1,y,z+1),(x+1,y+1,z+1),(x,y+1,z+1)],(x,y,z+1)),('+x',[(x+1,y,z),(x+1,y+1,z),(x+1,y+1,z+1),(x+1,y,z+1)],(x+1,y,z)),('+y',[(x,y+1,z),(x+1,y+1,z),(x+1,y+1,z+1),(x,y+1,z+1)],(x,y+1,z))):
        if nb not in V: polys.append((col(v,f),[P(*p) for p in pts]))
xs=[p[0] for _,ps in polys for p in ps]; ys=[p[1] for _,ps in polys for p in ps]
mx,my=min(xs)-u,min(ys)-u; W=max(xs)-mx+u; H=max(ys)-my+u
out=[f'<svg role="img" aria-label="Pré-visualização do jogador com a capa Roxo Elétrico" viewBox="0 0 {W:.0f} {H:.0f}" width="{W:.0f}" height="{H:.0f}" style="display:block">']
for cl,ps in polys:
    out.append(f'<polygon points="{" ".join(f"{a-mx:.1f},{b-my:.1f}" for a,b in ps)}" fill="{cl}" stroke="{cl}" stroke-width="0.6" stroke-linejoin="round"></polygon>')
out.append('</svg>')
svg=''.join(out); json.dump({'player':svg},open(sys.argv[1],'w')); print(round(W),round(H),len(svg))
open(sys.argv[1].replace('.json','.svg'),'w').write(svg.replace('<svg ','<svg xmlns="http://www.w3.org/2000/svg" ',1))
