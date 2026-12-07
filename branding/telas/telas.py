import json,re,sys
R='/tmp/claude-1000/s/775545777586/scratchpad/canvas/project'
G='/tmp/claude-1000/s/775545777586/scratchpad/gen'
cat=json.load(open(G+'/cat3d.json')); pl=json.load(open(G+'/player3d.json'))['player']
def sized(svg,w):
    m=re.search(r'viewBox="0 0 (\d+) (\d+)"',svg); W,H=int(m[1]),int(m[2])
    return re.sub(r'width="\d+" height="\d+"',f'width="{w}" height="{round(H*w/W)}"',svg,count=1)
FONTS='<link href="https://fonts.googleapis.com/css2?family=Saira:ital,wght@0,700;1,700;1,800;1,900&amp;family=Inter:wght@400;500;600&amp;display=swap" rel="stylesheet">'
CARD='background: #15121F; border: 1px solid #2A2438'
H2='margin: 0; font-family: Saira, sans-serif; font-style: italic; font-weight: 800; font-size: 20px'
LBL='font-size: 13px; letter-spacing: 2px; color: #A78BFA; font-weight: 600'
MUTED='color: #B9B3C9'
BTN='display: inline-flex; align-items: center; justify-content: center; gap: 8px; min-height: 44px; padding: 0 20px; background: #7C3AED; color: #FFFFFF; border: 0; font-family: Saira, sans-serif; font-style: italic; font-weight: 800; font-size: 16px; text-decoration: none; transform: skewX(-10deg)'
BTN2='display: inline-flex; align-items: center; justify-content: center; gap: 8px; min-height: 44px; padding: 0 18px; background: transparent; color: #F4F1FA; border: 1px solid #3A3350; font-weight: 600; font-size: 14px; text-decoration: none'
def ico(d,s=20): return f'<svg aria-hidden="true" width="{s}" height="{s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"></path></svg>'
I={'plus':'M12 5v14M5 12h14','folder':'M3 6h6l2 2h10v11H3z','dots':'M5 12h.01M12 12h.01M19 12h.01','search':'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM21 21l-5-5','check':'M5 12l5 5 9-10','upload':'M12 16V4m0 0l-4 4m4-4l4 4M4 17v3h16v-3','lock':'M6 11h12v10H6zM8 11V7a4 4 0 0 1 8 0v4','chev':'M6 9l6 6 6-6','x':'M6 6l12 12M18 6L6 18'}
def doc(title,body,js='class Component extends DCLogic {\nrenderVals() { return {}; }\n}',props='{"$preview":{"width":1280,"height":800}}',extra_style=''):
    return f'''<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<title>{title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
{FONTS}
<style>
body{{margin:0;background:#0B0912}}
a{{color:#C4B5FD}}a:hover{{color:#EDE9FE}}
button{{font:inherit;cursor:pointer}}
{extra_style}
</style>
</helmet>
{body}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{props}'>
{js}
</script>
</body>
</html>'''
def shell(active,heading,sub,main,top_extra=''):
    return f'''<div style="min-height: 800px; background: #0B0912; color: #F4F1FA; font-family: Inter, sans-serif; display: flex; flex-wrap: wrap">
<div style="flex: 1 1 220px; max-width: 240px; display: flex">
<dc-import name="Sidebar" active="{active}" hint-size="240px,800px"></dc-import>
</div>
<main style="flex: 999 1 560px; min-width: 0; padding: 32px 40px; box-sizing: border-box; display: flex; flex-direction: column; gap: 24px">
<div style="display: flex; justify-content: space-between; align-items: flex-end; gap: 16px; flex-wrap: wrap">
<div style="display: flex; flex-direction: column; gap: 4px">
<h1 style="margin: 0; font-family: Saira, sans-serif; font-style: italic; font-weight: 900; font-size: 40px; line-height: 1.05">{heading}</h1>
<p style="margin: 0; font-size: 15px; {MUTED}">{sub}</p>
</div>
<div style="display: flex; gap: 12px; align-items: center; flex-wrap: wrap">{top_extra}<a href="Contas.dc.html" style="display: flex; align-items: center; gap: 10px; background: #15121F; border: 1px solid #2A2438; color: #F4F1FA; padding: 8px 14px 8px 8px; min-height: 44px; box-sizing: border-box; text-decoration: none"><div style="width: 28px; height: 28px; background: #2A2438" aria-hidden="true"></div>[seu nick]{ico(I["chev"],16)}</a></div>
</div>
{main}
</main>
</div>'''
files={}
# ---------- Sidebar
NAV=[('inicio','Início','Launcher.dc.html','M3 11l9-7 9 7v9a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1z'),
('instancias','Instâncias','Instancias.dc.html','M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z'),
('conteudo','Mods e conteúdo','Conteudo.dc.html','M12 3v12m0 0l-4-4m4 4l4-4M4 17v3h16v-3'),
('cosmeticos','Cosméticos','Cosmeticos.dc.html','M6 3l6 3 6-3 3 5-3 2v11H6V10L3 8z')]
NAV2=[('contas','Contas','Contas.dc.html','M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21c0-4 4-6 8-6s8 2 8 6'),
('config','Configurações','Configuracoes.dc.html','M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1')]
item='''<sc-if value="{{it.on}}" hint-placeholder-val="{{false}}"><a href="{{it.href}}" aria-current="page" style="display: flex; align-items: center; gap: 12px; padding: 12px; min-height: 44px; box-sizing: border-box; color: #F4F1FA; text-decoration: none; background: #1D1829; border-left: 3px solid #7C3AED; font-weight: 600"><svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="{{it.d}}"></path></svg>{{it.label}}</a></sc-if>
<sc-if value="{{it.off}}" hint-placeholder-val="{{true}}"><a href="{{it.href}}" style="display: flex; align-items: center; gap: 12px; padding: 12px 12px 12px 15px; min-height: 44px; box-sizing: border-box; color: #B9B3C9; text-decoration: none"><svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="{{it.d}}"></path></svg>{{it.label}}</a></sc-if>'''
sb_body=f'''<nav aria-label="Menu principal" style="width: 100%; min-height: 800px; height: 100%; background: #100D18; border-right: 1px solid #221D2E; padding: 24px 16px; display: flex; flex-direction: column; gap: 4px; box-sizing: border-box; font-family: Inter, sans-serif">
<a href="Launcher.dc.html" style="display: flex; align-items: center; gap: 12px; padding: 0 8px 24px; color: #F4F1FA; text-decoration: none">{sized(cat["head"],36)}<span style="font-family: Saira, sans-serif; font-style: italic; font-weight: 900; font-size: 22px; letter-spacing: -0.5px">LIGEIRINHO</span></a>
<sc-for list="{{{{top}}}}" as="it" hint-placeholder-count="4">
{item}
</sc-for>
<div style="flex: 1"></div>
<sc-for list="{{{{bottom}}}}" as="it" hint-placeholder-count="2">
{item}
</sc-for>
</nav>'''
sb_js='class Component extends DCLogic {\nrenderVals() {\nconst a = this.props.active ?? "inicio";\nconst mk = (l) => l.map(([id, label, href, d]) => ({ id, label, href, d, on: a === id, off: a !== id }));\nreturn { top: mk(' + json.dumps([list(x) for x in NAV],ensure_ascii=False) + '), bottom: mk(' + json.dumps([list(x) for x in NAV2],ensure_ascii=False) + ') };\n}\n}'
files['Sidebar.dc.html']=doc('Ligeirinho — menu lateral',sb_body,sb_js,'{"active":{"editor":"enum","options":["inicio","instancias","conteudo","cosmeticos","contas","config"],"default":"inicio"},"$preview":{"width":240,"height":800}}')
# ---------- Instâncias
def inst(nome,ver,loader,desc,status,cor):
    return f'''<article style="{CARD}; display: flex; flex-direction: column">
<div style="height: 96px; background: linear-gradient(115deg, {cor} 0%, #15121F 85%); display: flex; align-items: flex-end; padding: 16px; box-sizing: border-box; gap: 8px">
<span style="background: #0B0912; padding: 4px 10px; font-family: Saira, sans-serif; font-style: italic; font-weight: 800; font-size: 15px">{ver}</span><span style="background: #0B0912; padding: 4px 10px; font-size: 13px; font-weight: 600">{loader}</span>
</div>
<div style="padding: 20px; display: flex; flex-direction: column; gap: 8px; flex: 1">
<h2 style="{H2}">{nome}</h2>
<p style="margin: 0; font-size: 14px; line-height: 1.5; {MUTED}">{desc}</p>
<p style="margin: 0; font-size: 13px; color: #C4B5FD">{status}</p>
</div>
<div style="padding: 0 20px 20px; display: flex; gap: 8px; align-items: center">
<button type="button" style="{BTN}; flex: 1">JOGAR</button>
<button type="button" aria-label="Abrir pasta" style="{BTN2}; padding: 0 12px">{ico(I["folder"])}</button>
<button type="button" aria-label="Mais opções" style="{BTN2}; padding: 0 12px">{ico(I["dots"])}</button>
</div>
</article>'''
inst_main=f'''<div style="display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 20px">
{inst("PvP clássico","1.8.9","Forge","Ligeirinho Client com seus mods Forge de PvP.","Pronta para jogar","#7C3AED")}
{inst("Mais recente","26.3","Fabric","Ligeirinho Client com o Boost de desempenho (Sodium, Lithium e outros).","Pronta para jogar","#5B21B6")}
{inst("Survival da galera","26.3","Fabric","Modpack importado de um arquivo .mrpack.","Atualização disponível","#3B2A6B")}
</div>
<button type="button" style="border: 2px dashed #3A3350; background: transparent; color: #B9B3C9; min-height: 96px; display: flex; align-items: center; justify-content: center; gap: 10px; font-size: 16px; font-weight: 600">{ico(I["plus"])}Criar instância</button>
<section style="{CARD}; padding: 24px; display: flex; flex-direction: column; gap: 14px">
<h2 style="{H2}">Importar de outro launcher</h2>
<p style="margin: 0; font-size: 14px; {MUTED}">Traz instâncias, mods e mundos sem baixar tudo de novo.</p>
<div style="display: flex; gap: 10px; flex-wrap: wrap">
<button type="button" style="{BTN2}">Launcher oficial</button><button type="button" style="{BTN2}">Prism Launcher</button><button type="button" style="{BTN2}">Modrinth App</button><button type="button" style="{BTN2}">CurseForge</button><button type="button" style="{BTN2}">Arquivo .mrpack</button>
</div>
</section>'''
files['Instancias.dc.html']=doc('Ligeirinho — instâncias',shell('instancias','Instâncias','Cada instância tem a sua versão, os seus mods e as suas configurações.',inst_main,f'<button type="button" style="{BTN}">{ico(I["plus"],18)}NOVA</button>'))
# ---------- Conteúdo
mods=[('S','Sodium','Motor de renderização que aumenta muito o FPS.','Desempenho',True),('I','Iris Shaders','Suporte a shaders, compatível com o Sodium.','Visual',False),('L','Lithium','Otimiza a lógica do jogo sem mudar o comportamento.','Desempenho',True),('F','FerriteCore','Reduz o uso de memória.','Desempenho',True),('M','Mod Menu','Lista de mods e configurações dentro do jogo.','Utilidade',False)]
rows=''.join(f'''<div style="display: flex; align-items: center; gap: 16px; padding: 16px 20px; border-top: 1px solid #221D2E">
<div style="width: 48px; height: 48px; flex: none; background: #241F36; display: flex; align-items: center; justify-content: center; font-family: Saira, sans-serif; font-style: italic; font-weight: 900; font-size: 22px; color: #C4B5FD" aria-hidden="true">{a}</div>
<div style="flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px">
<div style="display: flex; gap: 10px; align-items: center; flex-wrap: wrap"><span style="font-weight: 600; font-size: 16px">{n}</span><span style="font-size: 12px; padding: 2px 8px; background: #221D2E; color: #C4B5FD">{t}</span></div>
<span style="font-size: 14px; {MUTED}">{d}</span>
</div>
{f'<span style="display: inline-flex; align-items: center; gap: 6px; font-size: 14px; color: #C4B5FD; min-height: 44px">{ico(I["check"],18)}Instalado</span>' if ok else f'<button type="button" style="{BTN}">INSTALAR</button>'}
</div>''' for a,n,d,t,ok in mods)
tabs='''<div role="tablist" aria-label="Tipo de conteúdo" style="display: flex; gap: 4px; border-bottom: 1px solid #2A2438; flex-wrap: wrap">
<sc-for list="{{tabs}}" as="t" hint-placeholder-count="4">
<sc-if value="{{t.on}}" hint-placeholder-val="{{false}}"><button type="button" role="tab" aria-selected="true" onClick="{{t.pick}}" style="background: transparent; border: 0; border-bottom: 3px solid #7C3AED; color: #F4F1FA; padding: 12px 16px; min-height: 44px; font-weight: 600; font-size: 15px">{{t.label}}</button></sc-if>
<sc-if value="{{t.off}}" hint-placeholder-val="{{true}}"><button type="button" role="tab" aria-selected="false" onClick="{{t.pick}}" style="background: transparent; border: 0; border-bottom: 3px solid transparent; color: #B9B3C9; padding: 12px 16px; min-height: 44px; font-size: 15px">{{t.label}}</button></sc-if>
</sc-for>
</div>'''
cont_main=f'''{tabs}
<div style="display: flex; gap: 12px; flex-wrap: wrap">
<label style="flex: 1 1 320px; display: flex; align-items: center; gap: 10px; background: #15121F; border: 1px solid #2A2438; padding: 0 14px; min-height: 48px; color: #B9B3C9">{ico(I["search"])}<span style="position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0)">Buscar no Modrinth</span><input type="search" placeholder="Buscar mods no Modrinth" style="flex: 1; background: transparent; border: 0; color: #F4F1FA; font: inherit; font-size: 15px; outline: none"></label>
<label style="display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: #B9B3C9">Instalar em<select style="background: #15121F; color: #F4F1FA; border: 1px solid #2A2438; min-height: 44px; padding: 0 12px; font: inherit; font-size: 14px"><option>Mais recente · 26.3 Fabric</option><option>PvP clássico · 1.8.9 Forge</option><option>Survival da galera · 26.3 Fabric</option></select></label>
</div>
<div style="background: #1D1829; border: 1px solid #3A2A66; padding: 16px 20px; display: flex; gap: 16px; align-items: center; flex-wrap: wrap">
<div style="flex: 1; min-width: 260px; display: flex; flex-direction: column; gap: 4px"><span style="font-family: Saira, sans-serif; font-style: italic; font-weight: 800; font-size: 17px">Boost de desempenho ligado</span><span style="font-size: 14px; {MUTED}">Sodium, Lithium, FerriteCore e ImmediatelyFast são instalados sozinhos nesta instância.</span></div>
<label style="display: flex; align-items: center; gap: 10px; font-size: 14px; min-height: 44px"><input type="checkbox" checked style="width: 20px; height: 20px; accent-color: #7C3AED">Boost</label>
</div>
<section aria-label="Resultados" style="{CARD}">
<div style="padding: 14px 20px; font-size: 13px; {MUTED}">Fonte: Modrinth · compatível com 26.3 Fabric</div>
{rows}
</section>'''
cont_js='class Component extends DCLogic {\nconstructor(p) { super(p); this.state = { tab: "mods" }; }\nrenderVals() {\nconst l = [["mods","Mods"],["packs","Resource packs"],["shaders","Shaders"],["modpacks","Modpacks"]];\nreturn { tabs: l.map(([id, label]) => ({ label, on: this.state.tab === id, off: this.state.tab !== id, pick: () => this.setState({ tab: id }) })) };\n}\n}'
files['Conteudo.dc.html']=doc('Ligeirinho — mods e conteúdo',shell('conteudo','Mods e conteúdo','Mods, resource packs, shaders e modpacks do Modrinth, com as dependências.',cont_main),cont_js)
# ---------- Cosméticos
thumbs={'cape1':'<div style="width: 40px; height: 60px; background: repeating-linear-gradient(135deg, #7C3AED 0 8px, #A78BFA 8px 11px)"></div>',
'cape2':'<div style="width: 40px; height: 60px; background: linear-gradient(180deg, #2A1A52, #0B0912); border: 2px solid #7C3AED; box-sizing: border-box"></div>',
'cape3':'<div style="width: 40px; height: 60px; background: #EDE9FE; border-top: 10px solid #7C3AED; box-sizing: border-box"></div>',
'pet':sized(cat['head'],52),
'wings':'<div style="display: flex; gap: 6px"><div style="width: 26px; height: 40px; background: #A78BFA; transform: skewY(-25deg)"></div><div style="width: 26px; height: 40px; background: #A78BFA; transform: skewY(25deg)"></div></div>',
'halo':'<div style="width: 56px; height: 18px; border: 5px solid #C4B5FD; border-radius: 50%; box-sizing: border-box"></div>'}
COS=[('cape1','Capa Roxo Elétrico','Capa'),('cape2','Capa Noturna','Capa'),('cape3','Capa Lilás','Capa'),('pet','Gato preto','Pet'),('wings','Asas de bloco','Asas'),('halo','Halo lilás','Chapéu')]
cards='''<sc-for list="{{items}}" as="c" hint-placeholder-count="6">
<sc-if value="{{c.on}}" hint-placeholder-val="{{false}}"><button type="button" aria-pressed="true" onClick="{{c.pick}}" style="background: #1D1829; border: 2px solid #7C3AED; color: #F4F1FA; padding: 0; text-align: left; display: flex; flex-direction: column"><THUMB><span style="padding: 12px 14px 2px; font-weight: 600; font-size: 14px">{{c.name}}</span><span style="padding: 0 14px 12px; font-size: 13px; color: #C4B5FD">Equipado</span></button></sc-if>
<sc-if value="{{c.off}}" hint-placeholder-val="{{true}}"><button type="button" aria-pressed="false" onClick="{{c.pick}}" style="background: #15121F; border: 2px solid #2A2438; color: #F4F1FA; padding: 0; text-align: left; display: flex; flex-direction: column"><THUMB><span style="padding: 12px 14px 2px; font-weight: 600; font-size: 14px">{{c.name}}</span><span style="padding: 0 14px 12px; font-size: 13px; color: #B9B3C9">{{c.kind}}</span></button></sc-if>
</sc-for>'''
thumb_sw=''.join(f'<sc-if value="{{{{c.is_{k}}}}}" hint-placeholder-val="{{{{false}}}}">{v}</sc-if>' for k,v in thumbs.items())
cards=cards.replace('<THUMB>',f'<div style="height: 96px; width: 100%; background: #0B0912; display: flex; align-items: center; justify-content: center" aria-hidden="true">{thumb_sw}</div>')
cos_main=f'''<div style="display: flex; gap: 24px; flex-wrap: wrap">
<div style="flex: 1 1 340px; min-height: 520px; background: radial-gradient(circle at 50% 60%, #2A1A52 0%, #15121F 55%, #0B0912 100%); border: 1px solid #2A2438; display: flex; align-items: flex-end; justify-content: center; gap: 8px; padding: 32px; box-sizing: border-box">
{sized(pl,150)}
<div style="margin-bottom: 4px">{sized(cat["big"],120)}</div>
</div>
<div style="flex: 999 1 420px; min-width: 0; display: flex; flex-direction: column; gap: 16px">
<div style="display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 14px">
{cards}
</div>
<div style="{CARD}; padding: 20px; display: flex; gap: 16px; align-items: center; flex-wrap: wrap">
<div style="flex: 1; min-width: 240px; display: flex; flex-direction: column; gap: 4px"><span style="font-weight: 600">Sua própria capa</span><span style="font-size: 14px; {MUTED}">Envie um PNG e ajuste no editor. Só quem usa o Ligeirinho vê seus cosméticos.</span></div>
<button type="button" style="{BTN2}">{ico(I["upload"],18)}Enviar capa</button>
</div>
</div>
</div>'''
cos_js='class Component extends DCLogic {\nconstructor(p) { super(p); this.state = { cape: "cape1", pet: "pet", other: "" }; }\nrenderVals() {\nconst l = ' + json.dumps([list(x) for x in COS],ensure_ascii=False) + ';\nconst slot = (k) => k === "Capa" ? "cape" : (k === "Pet" ? "pet" : "other");\nconst ks = ' + json.dumps(list(thumbs)) + ';\nconst items = l.map(([id, name, kind]) => {\nconst s = slot(kind); const on = this.state[s] === id;\nconst o = { name, kind, on, off: !on, pick: () => this.setState({ [s]: on && s !== "cape" ? "" : id }) };\nks.forEach((k) => { o["is_" + k] = k === id; });\nreturn o;\n});\nreturn { items };\n}\n}'
files['Cosmeticos.dc.html']=doc('Ligeirinho — cosméticos',shell('cosmeticos','Cosméticos','Clique para equipar. Capa, pet e acessório têm um espaço cada.',cos_main),cos_js)
# ---------- Contas
def acc(n,status,ativa):
    right=f'<span style="font-size: 13px; color: #C4B5FD; display: inline-flex; gap: 6px; align-items: center">{ico(I["check"],16)}Em uso</span>' if ativa else f'<button type="button" style="{BTN2}">Usar esta conta</button>'
    return f'''<div style="display: flex; align-items: center; gap: 16px; padding: 18px 20px; {"background: #1D1829; border: 2px solid #7C3AED" if ativa else "background: #15121F; border: 2px solid #2A2438"}">
<div style="width: 48px; height: 48px; background: #2A2438; flex: none" aria-hidden="true"></div>
<div style="flex: 1; display: flex; flex-direction: column; gap: 2px"><span style="font-weight: 600; font-size: 16px">{n}</span><span style="font-size: 13px; {MUTED}">{status}</span></div>
{right}
<button type="button" aria-label="Remover {n}" style="{BTN2}; padding: 0 12px; border-color: transparent">{ico(I["x"],18)}</button>
</div>'''
contas_main=f'''<div style="display: flex; gap: 24px; flex-wrap: wrap; align-items: flex-start">
<section style="flex: 1 1 380px; display: flex; flex-direction: column; gap: 12px">
<h2 style="{H2}">Suas contas</h2>
{acc("[seu nick]","Conta Microsoft · Minecraft: Java Edition",True)}
{acc("[conta 2]","Conta Microsoft · Minecraft: Java Edition",False)}
</section>
<section style="flex: 1 1 380px; {CARD}; padding: 28px; display: flex; flex-direction: column; gap: 18px">
<h2 style="{H2}">Adicionar conta Microsoft</h2>
<a href="#" style="{BTN}; align-self: flex-start">ENTRAR PELO NAVEGADOR</a>
<div style="display: flex; align-items: center; gap: 12px; font-size: 13px; {MUTED}"><div style="flex: 1; height: 1px; background: #2A2438"></div>ou entre com um código<div style="flex: 1; height: 1px; background: #2A2438"></div></div>
<div style="display: flex; flex-direction: column; gap: 10px">
<span style="font-size: 14px; color: #E4E0EE">Em outro aparelho, abra <a href="#">microsoft.com/link</a> e digite:</span>
<div style="background: #0B0912; border: 1px dashed #7C3AED; padding: 16px; text-align: center; font-family: Saira, sans-serif; font-style: italic; font-weight: 900; font-size: 32px; letter-spacing: 6px">[CÓDIGO]</div>
<span style="font-size: 13px; {MUTED}">Aguardando você entrar…</span>
</div>
<div style="display: flex; gap: 10px; align-items: flex-start; font-size: 13px; line-height: 1.5; color: #B9B3C9; border-top: 1px solid #2A2438; padding-top: 16px">{ico(I["lock"],18)}<span>Sua senha é digitada só no site da Microsoft. O Ligeirinho guarda o acesso criptografado no chaveiro do sistema e nunca envia seus tokens para servidores nossos.</span></div>
</section>
</div>'''
files['Contas.dc.html']=doc('Ligeirinho — contas',shell('contas','Contas','Entre com a conta Microsoft que tem o Minecraft: Java Edition.',contas_main))
# ---------- Configurações
FLD='display: flex; flex-direction: column; gap: 6px; font-size: 14px; font-weight: 600'
SEL='background: #0B0912; color: #F4F1FA; border: 1px solid #2A2438; min-height: 44px; padding: 0 12px; font: inherit; font-weight: 400'
CHK='display: flex; align-items: flex-start; gap: 12px; font-size: 14px; line-height: 1.5; min-height: 44px'
CB='width: 20px; height: 20px; margin: 2px 0 0; accent-color: #7C3AED; flex: none'
def sec(i,t,body): return f'<section id="{i}" style="{CARD}; padding: 28px; display: flex; flex-direction: column; gap: 18px"><h2 style="{H2}">{t}</h2>{body}</section>'
cfg_main=f'''<div style="display: flex; gap: 24px; flex-wrap: wrap; align-items: flex-start">
<nav aria-label="Seções" style="flex: 1 1 180px; max-width: 200px; display: flex; flex-direction: column; gap: 2px">
<a href="#java" style="padding: 10px 12px; color: #F4F1FA; text-decoration: none; background: #1D1829; font-weight: 600">Java e memória</a><a href="#jogo" style="padding: 10px 12px; color: #B9B3C9; text-decoration: none">Jogo</a><a href="#launcher" style="padding: 10px 12px; color: #B9B3C9; text-decoration: none">Launcher</a><a href="#privacidade" style="padding: 10px 12px; color: #B9B3C9; text-decoration: none">Privacidade</a><a href="#sobre" style="padding: 10px 12px; color: #B9B3C9; text-decoration: none">Sobre</a>
</nav>
<div style="flex: 999 1 480px; min-width: 0; display: flex; flex-direction: column; gap: 20px">
{sec("java","Java e memória",f"""<div style="display: flex; flex-direction: column; gap: 10px"><div style="display: flex; justify-content: space-between; align-items: baseline"><label for="ram" style="font-size: 14px; font-weight: 600">Memória para o jogo</label><span style="font-family: Saira, sans-serif; font-style: italic; font-weight: 900; font-size: 26px; color: #C4B5FD">{{{{ram}}}} GB</span></div><input id="ram" type="range" min="2" max="16" step="1" value="{{{{ram}}}}" onChange="{{{{setRam}}}}" style="width: 100%; accent-color: #7C3AED; min-height: 44px"><span style="font-size: 13px; {MUTED}">Sugestão para este PC: [RAM sugerida]. Mais memória nem sempre dá mais FPS.</span></div>
<label style="{FLD}">Java<select style="{SEL}"><option>Automático, baixado da Mojang (recomendado)</option><option>Escolher um Java instalado…</option></select></label>
<label style="{FLD}">Argumentos da JVM<input type="text" placeholder="Opcional, para quem sabe o que está fazendo" style="{SEL}"></label>""")}
{sec("jogo","Jogo",f"""<label style="{FLD}">Resolução da janela<select style="{SEL}"><option>1280 × 720</option><option>1600 × 900</option><option>1920 × 1080</option></select></label>
<label style="{CHK}"><input type="checkbox" style="{CB}"><span>Abrir o jogo em tela cheia</span></label>""")}
{sec("launcher","Launcher",f"""<label style="{FLD}">Idioma<select style="{SEL}"><option>Português (Brasil)</option><option>English</option></select></label>
<label style="{FLD}">Quando o jogo abrir<select style="{SEL}"><option>Minimizar o launcher</option><option>Fechar o launcher</option><option>Deixar aberto</option></select></label>
<label style="{CHK}"><input type="checkbox" checked style="{CB}"><span>Atualizar o Ligeirinho automaticamente</span></label>""")}
{sec("privacidade","Privacidade",f"""<label style="{CHK}"><input type="checkbox" checked style="{CB}"><span><strong>Recursos online</strong><br><span style="{MUTED}">Cosméticos e amigos. Envia só o seu nome de jogador e UUID, confirmados pela Mojang. Desligado, o launcher e o jogo funcionam normalmente.</span></span></label>
<p style="margin: 0; font-size: 14px; color: #C4B5FD">Sem anúncios e sem telemetria.</p>""")}
{sec("sobre","Sobre",f"""<p style="margin: 0; font-size: 14px; line-height: 1.6; color: #E4E0EE">Ligeirinho Launcher [versão] · software livre sob a licença GPL-3.0 · <a href="https://github.com/VitorFerreiraCode/ligeirinho-launcher">código-fonte no GitHub</a></p>
<p style="margin: 0; font-size: 12px; letter-spacing: 0.5px; {MUTED}">NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.</p>""")}
</div>
</div>'''
cfg_js='class Component extends DCLogic {\nconstructor(p) { super(p); this.state = { ram: 4 }; }\nrenderVals() {\nreturn { ram: this.state.ram, setRam: (e) => this.setState({ ram: Number(e.target.value) }) };\n}\n}'
files['Configuracoes.dc.html']=doc('Ligeirinho — configurações',shell('config','Configurações','Valem para todas as instâncias, a menos que uma instância mude algo.',cfg_main),cfg_js,'{"$preview":{"width":1280,"height":1480}}')
for k in ('Instancias','Conteudo','Cosmeticos','Contas'):
    pass
for n,t in files.items(): open(R+'/'+n,'w').write(t); print(n,len(t))
