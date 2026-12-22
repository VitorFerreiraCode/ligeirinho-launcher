# Regras de trabalho

- Mudanças que precisam de teste vão em uma branch `teste/<slug>` e PR com a
  label `teste`. O título é o item do checklist e o corpo diz o que conferir.
- Nunca trabalhe diretamente na `main`.
- Gere versões de teste pelo workflow `versao-teste.yml`.
- Avisos de teste saem somente no canal e quando o dono pedir.

## Colaboradores

- A `main` só muda por PR aprovado pelo dono (@VitorFerreiraCode), com squash.
- Uma branch por item: `teste/<slug>`, `fix/<slug>`, `ci/<slug>` ou `docs/<slug>`.
- Preencha o modelo de PR. "Como o tester confere" vai para a release pública.
- Todo PR com a label `teste` traz a seção "## Detalhes para o tester" (O que foi
  feito, Para que serve, O que testar e Como testar, com passos numerados). Ela
  aparece no launcher, no botão "Não entendi".
- Só o dono mescla, cria tags e publica (versão de teste, oficial e anúncios).
  Colaboradores não rodam os workflows de publicação.
- Commits e PRs em pt-BR. Nunca cole keys, tokens ou dados de jogadores.
- Workflow que faz push na `main`, mexe em tags ou dispara outro workflow usa o
  segredo `PUBLICAR_TOKEN`, e o primeiro job confere quem disparou.
