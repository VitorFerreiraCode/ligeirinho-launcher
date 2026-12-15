// Markdown do Modrinth → HTML seguro. Tudo é escapado antes; só nascem as tags daqui, links só
// https (abrem pelo núcleo, no navegador do sistema) e imagens só do CDN do Modrinth (a CSP do app
// só deixa esse host). Sem dependência: o subconjunto cobre o que os projetos usam.

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')

const urlSegura = (u: string) => {
  const limpo = u.trim().replace(/&amp;/g, '&')
  return /^https:\/\/[^\s"'<>]+$/i.test(limpo) ? esc(limpo) : null
}
const imagemSegura = (u: string) => {
  const s = urlSegura(u)
  return s && /^https:\/\/cdn\.modrinth\.com\//i.test(s) ? s : null
}

/** Marcas dentro de uma linha: código, imagem, link, negrito, itálico, riscado. */
function inline(texto: string): string {
  const guardados: string[] = []
  const guardar = (h: string) => `\u0000${guardados.push(h) - 1}\u0000`
  let s = texto
  // HTML cru que os projetos usam (<img>, <a>, <br>): só o essencial, o resto vira texto.
  s = s.replace(/<img\b[^>]*?\bsrc=["']([^"']+)["'][^>]*>/gi, (_m, src: string) => {
    const u = imagemSegura(esc(src))
    return u ? guardar(`<img src="${u}" alt="" loading="lazy">`) : ''
  })
  s = s.replace(/<a\b[^>]*?\bhref=["']([^"']+)["'][^>]*>([\s\S]*?)<\/a>/gi, (_m, href: string, dentro: string) => {
    const u = urlSegura(esc(href))
    return u ? `[${dentro.replace(/<[^>]+>/g, '')}](${href})` : dentro
  })
  s = s.replace(/<br\s*\/?>/gi, '\n').replace(/<\/?(?:center|div|span|p|b|i|u|strong|em|details|summary|table|thead|tbody|tr|td|th|h[1-6]|ul|ol|li|font|sub|sup|kbd|hr)\b[^>]*>/gi, ' ')
  s = s.replace(/`([^`]+)`/g, (_m, c: string) => guardar(`<code>${esc(c)}</code>`))
  s = s.replace(/!\[([^\]]*)\]\(([^)\s]+)[^)]*\)/g, (_m, alt: string, src: string) => {
    const u = imagemSegura(esc(src))
    return u ? guardar(`<img src="${u}" alt="${esc(alt)}" loading="lazy">`) : ''
  })
  // [![alt](img)](link) já virou imagem acima; o link em volta continua valendo.
  s = s.replace(/\[([^\]]+)\]\(([^)\s]+)[^)]*\)/g, (_m, rotulo: string, href: string) => {
    const u = urlSegura(esc(href))
    return u ? guardar(`<a href="${u}" data-externo="1" rel="noopener noreferrer">${esc(rotulo).replace(/\u0000(\d+)\u0000/g, (_x, i: string) => `\u0000${i}\u0000`)}</a>`) : rotulo
  })
  s = esc(s)
  s = s.replace(/\*\*([^*]+)\*\*|__([^_]+)__/g, (_m, a: string, b: string) => `<strong>${a ?? b}</strong>`)
  s = s.replace(/(^|[\s(])\*([^*\s][^*]*)\*(?=[\s).,!?:;]|$)|(^|[\s(])_([^_\s][^_]*)_(?=[\s).,!?:;]|$)/g, (_m, p1: string, a: string, p2: string, b: string) => `${p1 ?? p2}<em>${a ?? b}</em>`)
  s = s.replace(/~~([^~]+)~~/g, '<del>$1</del>')
  s = s.replace(/(^|[\s(])(https:\/\/[^\s<>"')\]]+)/g, (_m, p: string, u: string) => {
    const seg = urlSegura(u)
    return seg ? `${p}<a href="${seg}" data-externo="1" rel="noopener noreferrer">${seg}</a>` : _m
  })
  let anterior = ''
  while (anterior !== s) {
    anterior = s
    s = s.replace(/\u0000(\d+)\u0000/g, (_m, i: string) => guardados[Number(i)] ?? '')
  }
  return s
}

export function markdownSeguro(fonte: string): string {
  const linhas = fonte.replace(/\r\n?/g, '\n').split('\n')
  const saida: string[] = []
  let paragrafo: string[] = []
  let lista: 'ul' | 'ol' | null = null
  let codigo: string[] | null = null
  let comentario = false
  const fecharParagrafo = () => {
    if (paragrafo.length) saida.push(`<p>${inline(paragrafo.join(' ').trim())}</p>`)
    paragrafo = []
  }
  const fecharLista = () => {
    if (lista) saida.push(`</${lista}>`)
    lista = null
  }
  for (const linha of linhas) {
    if (codigo) {
      if (/^\s*```/.test(linha)) {
        saida.push(`<pre><code>${esc(codigo.join('\n'))}</code></pre>`)
        codigo = null
      } else codigo.push(linha)
      continue
    }
    if (comentario) {
      if (linha.includes('-->')) comentario = false
      continue
    }
    if (linha.includes('<!--') && !linha.includes('-->')) { comentario = true; continue }
    const semComentario = linha.replace(/<!--[\s\S]*?-->/g, '')
    if (/^\s*```/.test(semComentario)) {
      fecharParagrafo(); fecharLista()
      codigo = []
      continue
    }
    const t = semComentario.trim()
    if (!t) { fecharParagrafo(); fecharLista(); continue }
    const h = /^(#{1,6})\s+(.*?)\s*#*$/.exec(t)
    if (h) {
      fecharParagrafo(); fecharLista()
      const n = Math.min(h[1]!.length + 2, 6)
      saida.push(`<h${n}>${inline(h[2]!)}</h${n}>`)
      continue
    }
    if (/^([-*_])(\s*\1){2,}$/.test(t)) { fecharParagrafo(); fecharLista(); saida.push('<hr>'); continue }
    const li = /^(?:([-*+])|(\d+)[.)])\s+(.*)$/.exec(t)
    if (li) {
      fecharParagrafo()
      const tipo = li[1] ? 'ul' : 'ol'
      if (lista !== tipo) { fecharLista(); lista = tipo; saida.push(`<${tipo}>`) }
      saida.push(`<li>${inline(li[3]!)}</li>`)
      continue
    }
    const q = /^>\s?(.*)$/.exec(t)
    if (q) {
      fecharParagrafo(); fecharLista()
      saida.push(`<blockquote>${inline(q[1]!)}</blockquote>`)
      continue
    }
    fecharLista()
    paragrafo.push(t)
  }
  if (codigo) saida.push(`<pre><code>${esc(codigo.join('\n'))}</code></pre>`)
  fecharParagrafo(); fecharLista()
  return saida.join('\n')
}
