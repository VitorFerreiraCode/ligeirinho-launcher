#!/usr/bin/env node
// Anuncia uma release no Discord, sem bot hospedado: um embed no canal de atualizações
// e uma mensagem com botões de download no canal do launcher.
// Sem dependências. Uso: node scripts/discord/anunciar.mjs --versao 1.0.0-beta.3 [--dry-run]
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const RAIZ = new URL('../../', import.meta.url);
const API_DISCORD = 'https://discord.com/api/v10';
const REPO_PADRAO = 'VitorFerreiraCode/ligeirinho-launcher';
// Cor da marca (hipótese: âmbar do boneco; ajuste se a marca usar outra).
const COR_MARCA = 0xf2a900;
const LIMITE_TITULO = 256;
const LIMITE_CAMPO = 1024;
const LIMITE_EMBED = 6000;
const TIMEOUT_MS = 15000;

const CATEGORIAS = [
  { chave: 'adicionado', nome: 'Adicionado', aliases: ['adicionado', 'novo', 'novidades'] },
  { chave: 'alterado', nome: 'Alterado', aliases: ['alterado', 'mudou', 'melhorias'] },
  { chave: 'corrigido', nome: 'Corrigido', aliases: ['corrigido', 'correcoes'] },
];

const PLATAFORMAS = [
  { rotulo: 'Windows', padrao: /\.(exe|msi)$/i },
  { rotulo: 'macOS (Apple Silicon)', padrao: /(aarch64|arm64).*\.dmg$/i },
  { rotulo: 'macOS (Intel)', padrao: /(x64|x86_64).*\.dmg$/i },
  { rotulo: 'Linux (AppImage)', padrao: /\.appimage$/i },
  { rotulo: 'Linux (.deb)', padrao: /\.deb$/i },
];

const normalizar = (texto) =>
  texto.trim().toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '');

const cortar = (texto, max) => (texto.length <= max ? texto : `${texto.slice(0, max - 1)}…`);

// Lê a seção "## <versao>" do CHANGELOG e separa os itens por categoria.
// Aceita Adicionado/Novo/Novidades, Alterado/Mudou/Melhorias, Corrigido/Correções.
export function parseChangelog(markdown, versao) {
  const categorias = { adicionado: [], alterado: [], corrigido: [] };
  const linhas = markdown.split(/\r?\n/);
  const inicio = linhas.findIndex((l) => {
    const m = /^##\s+(.+?)\s*$/.exec(l);
    return m !== null && m[1].replace(/^v/, '') === versao;
  });
  if (inicio === -1) return categorias;

  let atual = null;
  for (let i = inicio + 1; i < linhas.length && !/^##\s/.test(linhas[i]); i++) {
    const titulo = /^###\s+(.+?)\s*$/.exec(linhas[i]);
    if (titulo) {
      const cat = CATEGORIAS.find((c) => c.aliases.includes(normalizar(titulo[1])));
      atual = cat ? cat.chave : null;
      continue;
    }
    if (!atual) continue;
    const item = /^\s*[-*]\s+(.*)$/.exec(linhas[i]);
    const lista = categorias[atual];
    if (item) lista.push(item[1].trim());
    else if (linhas[i].trim() && lista.length) lista[lista.length - 1] += ` ${linhas[i].trim()}`;
  }
  return categorias;
}

// Junta os itens num valor de campo de até `limite` caracteres, cortando com "e mais N itens".
function montarValor(itens, limite) {
  const todos = itens.map((item) => `- ${cortar(item, 300)}`);
  const sufixo = (n) => (n > 0 ? `\n- e mais ${n} ${n === 1 ? 'item' : 'itens'}` : '');
  let valor = '';
  for (let i = 0; i < todos.length; i++) {
    const candidato = valor ? `${valor}\n${todos[i]}` : todos[i];
    const sobra = todos.length - i - 1;
    if (candidato.length + sufixo(sobra).length <= limite) {
      valor = candidato;
    } else {
      return (valor + sufixo(todos.length - i)).replace(/^\n/, '');
    }
  }
  return valor;
}

export function montarEmbed({ versao, categorias, linkRelease, agora = new Date() }) {
  const titulo = cortar(`Ligeirinho Launcher v${versao}`, LIMITE_TITULO);
  const descricao = 'Novidades desta versão. As notas completas estão na release.';
  let usado = titulo.length + descricao.length;
  const campos = [];

  for (const { chave, nome } of CATEGORIAS) {
    const itens = categorias[chave];
    if (itens.length === 0) continue;
    const orcamento = Math.min(LIMITE_CAMPO, LIMITE_EMBED - usado - nome.length);
    if (orcamento <= 0) break;
    const value = montarValor(itens, orcamento);
    campos.push({ name: nome, value, inline: false });
    usado += nome.length + value.length;
  }

  return {
    title: titulo,
    url: linkRelease,
    description: campos.length ? descricao : 'Esta versão ainda não tem notas no CHANGELOG.md.',
    color: COR_MARCA,
    fields: campos,
    timestamp: agora.toISOString(),
  };
}

// Mensagem do canal de atualizações: marca @everyone junto do embed (é o único aviso de nova versão).
export function montarMensagemAtualizacoes({ embed }) {
  return {
    content: '@everyone',
    embeds: [embed],
    allowed_mentions: { parse: ['everyone'] },
  };
}

// Mensagem do canal do launcher: um botão de link por plataforma, numa linha de ação (type 1).
export function montarMensagemLauncher({ versao, linkRelease, assets }) {
  const botoes = [];
  for (const { rotulo, padrao } of PLATAFORMAS) {
    const asset = assets.find((a) => padrao.test(a.name));
    if (asset) {
      botoes.push({ type: 2, style: 5, label: rotulo, url: asset.browser_download_url });
    }
  }
  return {
    content: `**Ligeirinho Launcher v${versao}** já está disponível. Notas da versão: ${linkRelease}`,
    components: botoes.length ? [{ type: 1, components: botoes }] : [],
    allowed_mentions: { parse: [] },
  };
}

async function buscarAssets(repo, versao, token) {
  const headers = { Accept: 'application/vnd.github+json', 'User-Agent': 'ligeirinho-anuncio' };
  if (token) headers.Authorization = `Bearer ${token}`;
  const res = await fetch(`https://api.github.com/repos/${repo}/releases/tags/v${versao}`, {
    headers,
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  if (!res.ok) throw new Error(`GitHub respondeu ${res.status} para a release v${versao}`);
  const json = await res.json();
  return json.assets ?? [];
}

async function enviar(canal, corpo, token) {
  const res = await fetch(`${API_DISCORD}/channels/${canal}/messages`, {
    method: 'POST',
    headers: {
      Authorization: `Bot ${token}`,
      'Content-Type': 'application/json',
      'User-Agent': 'ligeirinho-anuncio (DiscordBot)',
    },
    body: JSON.stringify(corpo),
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  if (!res.ok) throw new Error(`Discord respondeu ${res.status} no canal ${canal}: ${await res.text()}`);
}

function exigirEnv(nome) {
  const valor = process.env[nome];
  if (!valor) throw new Error(`Variável ${nome} não definida.`);
  return valor;
}

async function main() {
  const { values } = parseArgs({
    options: {
      versao: { type: 'string' },
      'dry-run': { type: 'boolean', default: false },
    },
    strict: true,
  });
  const versao = (values.versao ?? process.env.VERSAO ?? '').trim().replace(/^v/, '');
  if (!versao) throw new Error('Informe --versao (ex.: 1.0.0-beta.3).');

  const markdown = readFileSync(new URL('CHANGELOG.md', RAIZ), 'utf8');
  const categorias = parseChangelog(markdown, versao);
  if (Object.values(categorias).every((itens) => itens.length === 0)) {
    console.error(`Aviso: sem notas para ${versao} no CHANGELOG.md.`);
  }

  const repo = process.env.GITHUB_REPOSITORY || REPO_PADRAO;
  const linkRelease = `https://github.com/${repo}/releases/tag/v${versao}`;
  let assets = [];
  try {
    assets = await buscarAssets(repo, versao, process.env.GITHUB_TOKEN);
  } catch (erro) {
    console.error(`Aviso: ${erro.message}. A mensagem do launcher sai sem botões de download.`);
  }

  const embed = montarEmbed({ versao, categorias, linkRelease });
  const mensagemAtualizacoes = montarMensagemAtualizacoes({ embed });
  const mensagemLauncher = montarMensagemLauncher({ versao, linkRelease, assets });

  if (values['dry-run']) {
    console.log(JSON.stringify({ atualizacoes: mensagemAtualizacoes, launcher: mensagemLauncher }, null, 2));
    return;
  }

  const token = exigirEnv('DISCORD_BOT_TOKEN');
  await enviar(exigirEnv('DISCORD_CANAL_ATUALIZACOES'), mensagemAtualizacoes, token);
  await enviar(exigirEnv('DISCORD_CANAL_LAUNCHER'), mensagemLauncher, token);
  console.log(`Anúncio da v${versao} enviado.`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((erro) => {
    console.error(erro.message);
    process.exitCode = 1;
  });
}
