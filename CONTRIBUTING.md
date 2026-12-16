# Como contribuir

1. Nunca faça commit na `main`. Ela só muda por PR aprovado pelo dono
   (@VitorFerreiraCode), com squash.
2. Use uma branch por item, criada a partir da `main`:
   - `teste/<slug>`: mudança que precisa de teste;
   - `fix/<slug>`: correção que não precisa de teste;
   - `ci/<slug>`: workflows e automação;
   - `docs/<slug>`: documentação.
3. Abra o PR com o modelo preenchido. O título é o item do checklist. Se a
   mudança precisa de teste, coloque a label `teste`: o texto de "Como o tester
   confere" vai para a release de teste, que é pública.
4. Escreva commits e PRs em pt-BR, com acentos.
5. Nunca cole keys, tokens, senhas ou dados de jogadores em PR, issue ou commit.

## O que é só do dono

Só o dono mescla PRs e publica: versão de teste, versão oficial e anúncios.
Colaboradores não rodam os workflows de publicação nem criam ou apagam tags de
versão. Se alguém de fora disparar um deles, o workflow para no primeiro job.

O caminho de uma mudança até a versão oficial está em
[docs/fluxo-de-testes.md](docs/fluxo-de-testes.md).
