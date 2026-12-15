import assert from 'node:assert/strict';
import { test } from 'node:test';
import { montarEmbed, montarMensagemAtualizacoes, montarMensagemLauncher, parseChangelog } from './anunciar.mjs';

const CHANGELOG = `# Changelog

## 1.0.0-beta.3

### Novo
- Item novo um
- Item novo dois
  continuação na linha seguinte

### Mudou
- Algo mudou

### Corrigido
- Bug corrigido

## v1.0.0-beta.2

### Adicionado
- Coisa adicionada

### Alterado
- Coisa alterada

### Correções
- Outra correção
`;

test('lê as seções Novo/Mudou/Corrigido', () => {
  const c = parseChangelog(CHANGELOG, '1.0.0-beta.3');
  assert.deepEqual(c.adicionado, ['Item novo um', 'Item novo dois continuação na linha seguinte']);
  assert.deepEqual(c.alterado, ['Algo mudou']);
  assert.deepEqual(c.corrigido, ['Bug corrigido']);
});

test('lê as seções Adicionado/Alterado e aceita o prefixo v no título', () => {
  const c = parseChangelog(CHANGELOG, '1.0.0-beta.2');
  assert.deepEqual(c.adicionado, ['Coisa adicionada']);
  assert.deepEqual(c.alterado, ['Coisa alterada']);
  assert.deepEqual(c.corrigido, ['Outra correção']);
});

test('versão inexistente devolve categorias vazias', () => {
  const c = parseChangelog(CHANGELOG, '9.9.9');
  assert.deepEqual(c, { adicionado: [], alterado: [], corrigido: [] });
  const embed = montarEmbed({ versao: '9.9.9', categorias: c, linkRelease: 'https://x' });
  assert.equal(embed.fields.length, 0);
});

test('canal de atualizações marca @everyone junto do embed', () => {
  const embed = montarEmbed({ versao: '1.0.0', categorias: { adicionado: [], alterado: [], corrigido: [] }, linkRelease: 'https://x' });
  const msg = montarMensagemAtualizacoes({ embed });
  assert.equal(msg.content, '@everyone');
  assert.deepEqual(msg.embeds, [embed]);
  assert.deepEqual(msg.allowed_mentions, { parse: ['everyone'] });
});

test('canal do launcher não marca ninguém', () => {
  const msg = montarMensagemLauncher({ versao: '1.0.0', linkRelease: 'https://x', assets: [] });
  assert.deepEqual(msg.allowed_mentions, { parse: [] });
  assert.equal(msg.content.includes('@'), false);
});

test('corta os campos em 1024 e o embed em 6000', () => {
  const itens = Array.from({ length: 200 }, (_, i) => `item numero ${i} ${'x'.repeat(100)}`);
  const categorias = { adicionado: itens, alterado: itens, corrigido: itens };
  const embed = montarEmbed({ versao: '1.0.0', categorias, linkRelease: 'https://x' });
  let total = embed.title.length + embed.description.length;
  for (const campo of embed.fields) {
    assert.ok(campo.value.length <= 1024, `campo ${campo.name} com ${campo.value.length}`);
    assert.match(campo.value, /e mais \d+ iten/);
    total += campo.name.length + campo.value.length;
  }
  assert.ok(total <= 6000, `embed com ${total}`);
});
