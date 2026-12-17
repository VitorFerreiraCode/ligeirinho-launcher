# Fluxo de testes

## Keys

- **tester**: libera o cargo de tester e o checklist da rodada.
- **dev**, **admin** e **owner**: ativam o cargo indicado para a conta.
- **premium_beta**: libera o premium durante o beta. Até 01/01/2027, todos
  podem usar essa key. Quem fizer login até essa data recebe premium vitalício
  e o selo Beta.
- **premium_vitalicio**: libera o premium vitalício.

O tester ativa a key no launcher, baixa a versão indicada e abre o checklist.
Para cada item, marca **Funcionando**, **Com bug** ou **Não funciona**. Pode
anexar um print; o launcher inclui o log automaticamente. O que ele marca e
escreve fica salvo no computador até enviar. Depois de enviado, o item some da
lista dele e continua na dos outros testers.

**Não entendi** abre a explicação do item, que vem da seção "Detalhes para o
tester" do PR. Se ainda ficar dúvida, **Ainda não entendi** pede ajuda no canal
de testes (até 3 vezes por hora).

## Uma mudança por PR

Cada item do checklist tem uma branch e um PR próprios. Use a branch
`teste/<slug>` e a label `teste`. O título do PR deve ser o título do item; o
corpo descreve o que conferir. O setup cria as labels `teste` e
`precisa-corrigir`.

## Criar uma versão de teste

No repositório do produto, abra **Actions → Versão de teste → Run workflow**.
Informe uma versão como `1.0.4-tester.1`; no mod, o input não leva prefixo.
O workflow parte da `main`, incorpora os PRs com `teste` sem
`precisa-corrigir`, ajusta a versão e cria `tester/<versão>`. PRs com conflito
ficam de fora e aparecem no resumo do job. A tag anotada lista o resumo,
Minecraft e os títulos dos itens incluídos.

Para testar algo que já está na `main`, sem PR, use o campo `itens_extras`: um
item por linha, no formato `Título | o que conferir | detalhes`. No formulário do
GitHub, que tem uma linha só, separe os itens com `\n`. Os detalhes são opcionais
e também aceitam `\n`: a linha sem `|` continua os detalhes do item anterior, e as
linhas numeradas viram o passo a passo. Para separar as partes, escreva
`O que foi feito:`, `Para que serve:`, `O que testar:` e `Como testar:`. Aprovar
um item desses só muda o status dele.

O release é publicado e o painel registra os itens, sem enviar aviso. O aviso
sai só no canal e só quando o dono pedir pelo painel.

## Aprovar e publicar

No painel, aprove ou reprove cada item. Reprovar aplica
`precisa-corrigir` e registra um comentário; o PR deixa de entrar na próxima
versão até a label ser removida. Aprovar faz merge squash na `main`; se o PR já
foi mesclado ou fechado, só marca o item como aprovado.

Para aprovar de uma vez tudo o que os testers disseram que funciona, rode
**Actions → Administrar testes** com a ação `aprovar-funcionando`. Ela aprova, nos
testes abertos, os itens com pelo menos um relato e todos **Funcionando**, sem
postar nada no canal. Os PRs desses itens que ainda estiverem abertos são mesclados.

Depois de aprovados os itens, use **Publicar versão estável** no painel e
informe a versão sem `-tester`. O workflow ajusta os arquivos de versão na
`main`, cria a tag estável nesse commit e publica. O anúncio acontece uma vez,
no fim da publicação.

## Releases no GitHub

- Ficam públicas só as releases estáveis e a versão de teste atual de cada
  produto. `canal-tester` e `ligeirinho-client` são infraestrutura: guardam os
  arquivos que o launcher baixa e nunca são apagadas.
- Toda release de teste tem descrição: resumo, versões do Minecraft, como
  instalar e o checklist com o que conferir. O texto vem do resumo informado no
  workflow, do título de cada PR e da seção "Como o tester confere" (sem ela,
  do corpo inteiro). A release é pública, inclusive a do
  mod: não escreva nada reservado no corpo de um PR com a label `teste`.
- Publicar uma versão de teste apaga as releases de teste anteriores do mesmo
  produto, com as tags (`v*-tester.*` no launcher; `mod-v*-tester.*` no mod, nos
  dois repositórios).
- Promover para estável apaga as releases, as tags e as branches
  `tester/<versão>-tester.*` daquela versão, depois que a estável é publicada.
  Os testers do launcher passam a receber a estável. Se a publicação falhar,
  nada é apagado.

## Encerrar os testes abertos

Apagar uma release não encerra o teste no painel. Para encerrar todos de uma
vez, launcher e mod, rode **Actions → Administrar testes** no repositório do
launcher com a ação `limpar`. A API publica uma mensagem de resultado no canal
de testes para cada teste encerrado.

## Colaboradores

- A `main` só muda por PR aprovado pelo dono (@VitorFerreiraCode), com squash.
  Só o dono cria e apaga as tags `v*`, `mod-v*`, `canal-tester` e
  `ligeirinho-client`.
- Colaboradores abrem uma branch por item (`teste/`, `fix/`, `ci/` ou `docs/`) e
  preenchem o modelo de PR, com a label `teste` quando a mudança precisa de teste.
- Só o dono mescla e publica: versão de teste, versão oficial e anúncios. Os
  workflows de publicação param no primeiro job se outra pessoa disparar.
- Commits e PRs em pt-BR, sem keys, tokens ou dados de jogadores.

As regras completas estão em [CONTRIBUTING.md](../CONTRIBUTING.md).

## Token de publicação

### Nos workflows: `PUBLICAR_TOKEN`

Os rulesets não deixam o token padrão do GitHub Actions atualizar a `main` nem
mexer nas tags. Por isso, os workflows usam o segredo `PUBLICAR_TOKEN`, criado
nos dois repositórios (**Settings → Secrets and variables → Actions**). É um
token fine-grained **da conta do dono**, com acesso só a `ligeirinho-launcher` e
`ligeirinho-client` e estas permissões:

- **Contents: read and write**: push na `main`, tags, branches `tester/*` e
  releases;
- **Actions: read and write**: um workflow disparar outro;
- **Workflows: read and write**: push de `tester/*` quando um PR incluído muda
  arquivos em `.github/workflows`;
- **Metadata: read**: o GitHub marca sozinho.

Sem o segredo, o workflow para com um erro que diz o que falta.

### Na API: `GITHUB_PUBLICAR_TOKEN`

`GITHUB_PUBLICAR_TOKEN` precisa das permissões **Contents: read/write**,
**Pull requests: read/write** e **Actions: write** nos repositórios
`ligeirinho-launcher` e `ligeirinho-client`. O token também precisa poder
acessar os PRs e disparar os workflows desses dois repositórios.
