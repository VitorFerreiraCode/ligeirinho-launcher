import json,sys
C={'X':'#07060B','E':'#C4B5FD','P':'#0B0814','N':'#A78BFA','I':'#6D28D9','O':'#8B5CF6'}
def svg(rows,px,label,outline=True,extra=''):
    h=len(rows); w=max(len(r) for r in rows)
    g=[list(r.ljust(w,'.')) for r in rows]
    # pad 1 for outline
    g=[['.']*(w+2)]+[['.']+r+['.'] for r in g]+[['.']*(w+2)]
    H,W=h+2,w+2
    if outline:
        for y in range(H):
            for x in range(W):
                if g[y][x]=='.' and any(0<=y+dy<H and 0<=x+dx<W and g[y+dy][x+dx] not in '.O' for dy,dx in((1,0),(-1,0),(0,1),(0,-1))):
                    g[y][x]='O'
    out=[f'<svg role="img" aria-label="{label}" viewBox="0 0 {W} {H}" width="{W*px}" height="{H*px}" shape-rendering="crispEdges" style="display:block">']
    out.append(extra)
    for y in range(H):
        x=0
        while x<W:
            c=g[y][x]
            if c=='.': x+=1; continue
            x0=x
            while x<W and g[y][x]==c: x+=1
            out.append(f'<rect x="{x0}" y="{y}" width="{x-x0}" height="1" fill="{C[c]}"></rect>')
    out.append('</svg>')
    return ''.join(out)
head=["................",".X............X.",".XI..........IX.",".XII........IIX.",".XXXXXXXXXXXXXX.","XXXXXXXXXXXXXXXX","XXXXXXXXXXXXXXXX","XXXEEXXXXXXEEXXX","XXXEPXXXXXXEPXXX","XXXXXXXXXXXXXXXX","XXXXXXXNNXXXXXXX","XXXXXXXXXXXXXXXX",".XXXXXXXXXXXXXX.","..XXXXXXXXXXXX..","...XXXXXXXXXX..."]
run=["........................X...X","........................XX.XX",".......................XXXXXX",".....XX.................XXXEXX","......XX....XXXXXXXXXXXXXXXXXN",".......XXXXXXXXXXXXXXXXXXXXXX.","........XXXXXXXXXXXXXXXXXXXX..",".........XXXXXXXXXXXXXXXXXX...","........XX...............XX...","......XX...................XX.","....XX.......................XX"]
speed=''.join(f'<rect x="{x}" y="{y}" width="{w}" height="1" fill="#6D28D9"></rect>' for x,y,w in((0,5,4),(1,7,5),(0,9,3)))
mono=["X...X.......","XX.XX.......","XXXXX.......","XEXEX.......","XXXXX.......","XXXXX......X","XXXXX......X","XXXXX......X","XXXXXXXXXXXX","XXXXXXXXXXX."]
r={'head':svg(head,12,'Gato preto de frente em pixel art'),'run':svg(run,12,'Gato preto correndo em pixel art',extra=speed),'mono':svg(mono,16,'Monograma L em forma de gato'),
   'headSmall':svg(head,3,'Ícone do Ligeirinho'),'runSmall':svg(run,4,'Gato correndo')}
json.dump(r,open(sys.argv[1],'w'))
