# Beta

Um harness de agente pequeno, em Rust e sem crates externos, feito para um workshop. Tem a tela de terminal, o laço do agente, guardrails, hooks, seis provedores de IA (Claude, ChatGPT, GitHub Copilot, Grok, Antigravity e Kiro).

## Uso

- `make run` abre a tela (`cargo run --release`, com os servidores de linguagem embutidos).
- `make compile` compila em release, com os servidores de linguagem embutidos, e instala ou atualiza o binário em `~/.local/bin/beta` (ou na pasta de `BINDIR`); depois é só rodar `beta`.
- `make linux` compila o mesmo binário (servidores de linguagem embutidos e os provedores de `PROVIDERS`) para Linux, estático (musl), em `dist/linux/beta-x86_64` e `dist/linux/beta-aarch64`, que rodam em qualquer distribuição sem depender da libc, por exemplo dentro de um container. Liga com o `rust-lld` que vem com o Rust, sem toolchain de compilação cruzada; antes, uma vez, `rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl` (no toolchain que o `cargo` usa). No Linux, como no Mac, o `beta` fala HTTP pelo `curl`: a máquina ou o container precisa dele (`apt-get install -y curl ca-certificates`). `make linux-x86_64` ou `make linux-aarch64` compila só um.
- `make check` roda fmt, clippy com `-D warnings` e os testes.
- `make hooks` liga os hooks do git.
- `make deliver`, rodado no worktree da mudança, entrega: sobe a versão seguindo SemVer pelos Conventional Commits do branch (`feat` sobe o minor, `!` ou `BREAKING CHANGE:` o major, ou o minor enquanto o major for 0, qualquer outro o patch), faz o merge fast-forward em `main`, cria a tag `v<versão>` e envia as duas. `BUMP=major|minor|patch` força o nível. Um push em `main` sem versão nova é recusado pelo hook `pre-push`.

Na primeira vez a sessão abre sem modelo: conecte um provedor com `/connect` e escolha o modelo com `/model`. Na sessão:

- `/connect` abre a lista de provedores, com ✓ nos conectados: escolher um não conectado faz o login, escolher um conectado abre o painel com Disconnect e Back; `/connect <provedor>` faz o login OAuth da sua assinatura (abre o navegador ou mostra um código, conforme o provedor); `/connect <provedor> key` pede uma chave de API num campo que não mostra o que é digitado (ou deixe a chave na variável `<PROVEDOR>_API_KEY`); `/connect <provedor> off` desconecta. Uma chave digitada direto no comando é recusada, para não ficar na tela. O login e a chave de cada provedor ficam em `~/.beta/grants.json` (como `provider:<id>`), nunca no `config.json`, que guarda só o endereço e o método; um `config.json` antigo com tokens é limpo na primeira vez que a sessão abre.
- `/model` abre em passos: escolha Main, Small, Execute ou Review, depois o modelo, depois o esforço (menos no Execute e no Review), e ele volta ao primeiro passo (Back ou `esc` sai). É um painel só que muda de passo, sem fechar e abrir de novo; enquanto a lista de modelos carrega, ele mostra "Loading models…". O pequeno faz título, recap, sugestão e o agente `explore`; `/model small <id>` e `/model small off` o definem direto. O Execute roda o agente `implementer`; `/model execute <id>` e `/model execute off` o definem direto. O Review roda os três revisores; escolha um modelo diferente do principal (no Kiro há vários), porque um modelo que não escreveu o código pega o que o autor deixou passar; `/model review <id>` e `/model review off` o definem direto. Sem pequeno, Execute ou Review definido, vale o padrão do provedor, e o principal quando a conta não tem esse modelo. Trocar o principal no meio de uma conversa faz o próximo turno reler a conversa inteira no modelo novo, sem cache.
- `/status` e `/context` mostram o estado (o `/status` mostra também o gasto da sessão: chamadas, tokens, a parte lida do cache, os créditos que o Kiro informa e o custo estimado pela tabela de preços, com a divisão entre o agente principal, cada subagente e as chamadas laterais na aba Usage, e por tarefa quando o agente trabalha numa worktree `.agents/worktrees/<id>`; cada chamada fica registrada em `sessions/<id>.usage`, com o id da tarefa), `/recap` diz em uma ou duas frases onde a conversa está e o próximo passo, `/resume` retoma uma conversa (listada pelo título que o modelo pequeno dá depois da primeira troca, ou pelo que você der com `/rename <título>`), `/clear` começa outra, `/skills` lista as skills; digite `/` para ver todos os comandos.
- `/style` escolhe como o agente responde: `default`, `concise` (direto ao resultado), `proactive` (age sem parar para perguntar o rotineiro, mas confirma o que apaga ou mexe em sistema compartilhado), `explanatory` (explica as escolhas e os padrões do código) ou `learning` (pede que você escreva pequenos trechos de código). A escolha fica no `config.json`.
- `/config` abre as configurações, como no Claude Code: Language, Output style, Advisor, Suggestions e Insights, cada uma com o valor atual. `enter` liga ou desliga as que são on/off; Language abre a lista de idiomas (com Other para digitar outro) e Output style a mesma lista do `/style`. Com Language em `Portuguese`, o agente principal responde em português mesmo que você escreva em outra língua; código, comandos e caminhos ficam como estão, e arquivos, commits e o que vai para outros serviços seguem a convenção do projeto. `default` volta a responder na língua em que você escreve. `/config language Portuguese` define direto. A escolha fica no `config.json` como `language` e vale também para a interface: com Portuguese, Spanish, French, German ou Italian (ou o nome no próprio idioma, como `português`, `Español`, `Deutsch`, ou o código, como `pt-BR`, `fr`), menus, painéis, avisos, erros e atalhos aparecem nesse idioma na hora, sem reiniciar; com um idioma fora dessa lista, a interface fica em inglês e só as respostas do agente mudam.
- `/advisor on` deixa o agente consultar um modelo mais forte do mesmo provedor (no Kiro, o Opus), que lê a conversa inteira e aconselha antes de começar, quando ele empaca e antes de dar por pronto; fica desligado por padrão porque cada consulta custa uma chamada ao modelo grande.
- O agente `fork` herda a conversa inteira e faz uma tarefa paralela, reportando uma vez; os outros agentes começam do zero.
- Com `/suggest on`, depois de cada resposta o modelo pequeno sugere o próximo prompt, que aparece apagado na caixa vazia; `tab` usa a sugestão. Vem desligado; `/suggest off` desliga de novo.
- No modo shell (linha começando com `!`), o fim do comando aparece apagado a partir do histórico (`~/.beta/history.jsonl`, que guarda as últimas 500 linhas enviadas, de todas as sessões), como no Warp e no fish; `tab` ou `→` completa. Com `/suggest on`, depois de cada `!comando` o modelo pequeno também sugere o próximo comando (`!cargo test`, por exemplo), que aparece na caixa vazia ou logo depois do `!`.
- No modo shell, escreva o que quer em palavras, ou meio comando e meio palavras (`!ping meu ip`): com `/suggest on`, quando você para de digitar o modelo pequeno mostra o comando ao lado, apagado (`→ ping -c 4 $(curl -s ifconfig.me)  tab to use`), e o `tab` coloca ele na caixa, para rodar quando você der `enter`. Sem esperar, o `tab` pede na hora. Um pedido logo depois de rodar um comando ajusta esse comando (`!sem formatação` depois de `!curl ifconfig.me` vira `!curl -s ifconfig.me`). Comandos que apagam, sobrescrevem, reescrevem o histórico do git, fazem force push, instalam ou mostram segredos não são gerados.
- `/insights on` liga um observador: a cada três mensagens suas, o modelo principal avalia em silêncio se há algo da sessão que você provavelmente não percebeu e que custa caro não saber (uma decisão do agente, um resultado duvidoso, um conceito-chave). Quase sempre não diz nada; quando diz, aparece uma linha "Heads up" ou "You should know". `/learn` mostra a explicação e `/learn known` faz o assunto não voltar. Fica desligado por padrão porque cada avaliação custa uma chamada ao modelo principal.
- `/btw <pergunta>` responde uma pergunta à parte, sem ferramentas e sem entrar na conversa; se a resposta pedir ler arquivo ou rodar comando, ele diz isso em vez de prometer.
- No modo plano (`shift+tab`), o agente só lê: entende o pedido, passa as buscas ao agente `explore` e o desenho ao agente `plan`, confere os arquivos principais, pergunta o que não dá para decidir pelo código e apresenta um plano (contexto, a abordagem recomendada, os arquivos, o que reaproveitar e como verificar) para você aprovar. O plano abre num painel por cima da conversa, como no Claude Code: ele rola com a roda do mouse ou page up/down, as opções ficam fixas embaixo (aprovar e mudar para bypass de permissões, aprovar e confirmar cada edição, ou escrever o que mudar e dar enter) e aprovar tira a sessão do modo plano. Todo documento que o agente escreve para você aprovar (spec, história, cenários, bug, plano da implementação, `AGENTS.md`) abre nesse mesmo painel.
- O agente `explore` faz as pesquisas no código num modelo pequeno do mesmo provedor (no Kiro, `claude-haiku-4.5`), mais rápido e barato. Se a sua conta não lista esse modelo, ele usa o modelo que você escolheu.
- O agente `implementer` faz um passo mecânico e bem especificado num modelo intermediário (no Kiro, `claude-sonnet-5.5`; sem ele na conta, o modelo que você escolheu), só na pasta indicada, roda os testes pedidos e responde com os arquivos alterados, os comandos com o resultado e o que ficou em aberto. O agente principal planeja, entrega esses passos a ele e confere o resultado; o que é pequeno ou ambíguo ele faz sozinho. Cada fase pensa com um esforço próprio: `plan` alto, `implementer` médio; o principal e o pequeno (com o `explore`) usam o esforço escolhido para cada um no `/model`.
- Para achar código, `grep` aceita expressão regular (ou `literal: true` para texto puro) e `include` para filtrar por nome (`*.java`, `*.{ts,tsx}`), e `repo_map` mostra o mapa do repositório: os arquivos Java, Python, TypeScript/JavaScript e Rust mais citados pelo resto do código, com as declarações e as linhas, no tamanho em tokens pedido e com `focus` nos arquivos ou nomes da tarefa. As buscas e o `list_files` seguem os `.gitignore` do projeto.
- Cada agente que recebe uma tarefa ganha um id (`explore-1`, `plan-2`...). Com `send_message` para esse id, o agente principal continua a conversa com ele, que lembra do que já fez. Subagentes não chamam outros agentes nem mandam mensagens: o relatório deles volta para o principal. Quando o principal pede vários agentes na mesma resposta, eles trabalham ao mesmo tempo, assim como várias leituras de arquivo ou buscas pedidas juntas.
- As sessões abertas na mesma máquina (com o mesmo `~/.beta`) se enxergam: `list_agents` mostra os agentes desta sessão e as outras sessões, e `send_message` para o id de uma sessão deixa a mensagem na caixa dela. O agente de lá lê na próxima mensagem ou depois da próxima ferramenta, marcada como vinda de outro agente, nunca como aprovação sua. Uma sessão parada, esperando você digitar, acorda sozinha em até um segundo, responde e conta o que chegou.
- `shift+tab` troca o modo de permissão, `esc` interrompe o turno, `esc esc` com a caixa vazia desfaz a última troca (os arquivos alterados ficam como estão), digitar durante um turno enfileira o prompt, `ctrl+o` ou um clique expande um resultado dobrado.

As configurações, os logins e as conversas ficam em `~/.beta` (ou na pasta de `BETA_HOME`), criada só para o dono na primeira vez que o programa roda. `/status` mostra o caminho do `config.json`. A conversa é salva a cada passo (cada resposta do modelo com os resultados das ferramentas), não só no fim do turno: se o processo cair ou for morto no meio, o que já foi feito fica em `sessions/<id>.jsonl` e o `/resume` continua dali.

### Edição de contexto

Com `"context_editing": true` no `~/.beta/config.json`, ou `--setting context_editing=true` numa execução com `-p` (desligado por padrão), o agente principal cuida do próprio contexto, como no FreeHand da Microsoft. Depois de cada passo, as mensagens que o modelo recebe são gravadas em `~/.beta/sessions/<id>.context.json` (`{"messages":[...]}`, uma mensagem por linha, no mesmo formato do `sessions/<id>.jsonl`), e o prompt do agente diz onde está o arquivo. Se o agente editar esse arquivo (`read_file`, `write_file` e `edit_file` alcançam esse arquivo, e só ele fora do projeto, sem pedir aprovação em nenhum modo; o `bash` segue o modo de permissão), a versão editada é a que segue na próxima chamada: ele pode apagar, encurtar ou reorganizar o que quiser, como uma saída longa que já não serve. O que veio depois da última gravação (a chamada que editou e o resultado dela) entra depois das mensagens editadas; chamadas sem resultado e resultados sem chamada são descartados, e o agente recebe a nota `[beta] loaded your edited context (N -> M messages)`. Um arquivo inválido é recusado com uma nota e o contexto anterior continua; se o provedor recusar o contexto editado, volta o de antes da edição. A cópia aceita pelo provedor fica em `<id>.context.good.json`.

O seu histórico não muda: a tela, o `sessions/<id>.jsonl` e o `/resume` mostram a conversa inteira, e o `/resume` retoma o contexto editado. Com a edição ligada, as saídas antigas não são mascaradas e a compactação automática só roda como último recurso, quando a próxima chamada não caberia na janela (95% dela) ou quando o provedor recusa o turno por tamanho. Cada edição vira uma linha `{"record":"context_edit",...}` no `sessions/<id>.usage`, com mensagens e tokens estimados antes e depois. Uma edição muda o começo da conversa, então a próxima chamada não aproveita o cache do prompt dali em diante.

### Sem tela (`-p`)

`beta -p "<prompt>"` (ou `--print`) roda um único turno com o prompt na pasta atual, sem abrir a tela, e sai: código 0 quando o turno termina, outro código e a mensagem no stderr quando falha. Serve para scripts e para comparar com `claude -p` e `opencode run`. As opções, todas opcionais e só junto com `-p` (`--opção valor` ou `--opção=valor`):

- `--model <provedor:id>` e `--effort <low|medium|high|xhigh|max>` trocam o modelo principal e o esforço só nesta execução, no mesmo formato do `model` do `config.json` (`claude:claude-opus-5-5`); o `config.json` não muda.
- `--permission-mode <default|accept_edits|plan|bypass>`, `default` se omitido. Como não há ninguém para responder, a chamada que pediria aprovação volta ao modelo como erro de ferramenta, e o `ask_user` também, dizendo para ele decidir sozinho.
- `--setting <chave>=<valor>`, quantas vezes quiser, muda uma chave do `config.json` só nesta execução, sem gravá-la, como `--model`. O valor é lido como JSON e, se não for JSON válido, como texto: `--setting reminders=false`, `--setting 'reminders={"verify":false,"background":false}'`, `--setting advisor=true`. Uma chave que o `config.json` não tem é recusada com a lista das que existem.
- `--output-format <text|jsonl>`, `text` se omitido. `text` imprime só a resposta final. `jsonl` imprime um objeto JSON por linha conforme as coisas acontecem: `{"type":"text","text":..}` (o texto de cada resposta do modelo), `{"type":"tool_use","name":..,"input":{..}}`, `{"type":"tool_result","name":..,"ok":bool,"text":..}`, `{"type":"note","text":..}`, `{"type":"agent_start","id":..,"agent":..,"label":..}` e `{"type":"agent_done","id":..,"ok":bool,"text":..}`, e por último `{"type":"result","text":<resposta final>,"session":<id>,"duration_ms":N,"usage":{"calls":N,"input":N,"output":N,"cache_read":N,"cache_write":N,"cost":F},"models":{"<provedor:id>":chamadas},"tools":{"<ferramenta>":vezes}}`. O `usage` e o `models` somam todas as chamadas da execução, subagentes e chamadas laterais (o título) incluídos, os mesmos números de `sessions/<id>.usage`; `tools` conta as ferramentas do agente principal e dos subagentes. Com a edição de contexto ligada, a linha também traz `"context_edits":N`, quantas vezes o agente editou o próprio contexto.

Os comandos que o turno deixou rodando em segundo plano são parados antes de sair, e agentes em segundo plano (`background: true`) são recusados, já que ninguém estaria lá para receber o relatório. A conversa fica salva em `~/.beta/sessions` como qualquer outra, com título, e `/resume` acha ela depois.

Sem login guardado, o Claude também entra pela variável `CLAUDE_CODE_OAUTH_TOKEN`, a mesma do Claude Code: o token longo que `claude setup-token` gera vale como o login OAuth da assinatura, com os mesmos cabeçalhos. Assim, numa pasta `BETA_HOME` vazia (dentro de um container, por exemplo), `CLAUDE_CODE_OAUTH_TOKEN=... beta -p "..." --model claude:claude-sonnet-5-5` funciona sem `/connect` e sem nenhuma pergunta. Um login guardado com `/connect claude` tem a preferência, porque se renova sozinho; o token da variável nunca se renova (quando ele vence, gere outro), nunca é gravado em disco nem no `config.json`, e nunca chega aos comandos que o agente roda, mesmo que um nome ou prefixo em `environment` o cubra. `/connect claude off` desliga os dois até o fim da sessão. A variável lida é a configuração `token_variable` do provedor (`"settings": {"claude": {"token_variable": "OUTRA"}}` no `config.json` troca o nome; vazia, desliga).

### Marca

O nome do programa está numa linha só, `name = "beta"` no `brand.toml` da raiz. Para outra empresa, troque essa linha e rode `make compile`: o binário passa a se chamar pelo novo nome, e com ele a pasta pessoal (`~/.<nome>`), as variáveis (`<NOME>_HOME` e as outras), o link de pareamento do celular (`<nome>://`) e os atributos da telemetria (`<nome>.task.id`). O nome precisa começar com letra minúscula e ter só letras minúsculas, dígitos ou hífens, até 32; um nome fora disso não compila. Este documento usa o nome padrão: onde se lê `beta`, `~/.beta` ou `BETA_HOME`, vale o nome do seu `brand.toml`. A pasta de cada repositório não muda com o nome: é sempre `.agents/`.

## Fluxo de uma tarefa

`/task <id da tarefa>` leva uma tarefa do tracker até o pull request aberto, parando em cada portão humano. Cada etapa também é um comando próprio:

| Comando | O que faz | Onde o humano entra |
|---|---|---|
| `/story` | Escreve a história com o PO antes de ela existir no tracker: pergunta primeiro a intenção (para quem, o que falta, por que agora, como saber que deu certo), lê os links (Figma, wiki) e as imagens coladas, segue o formato das histórias recentes do projeto e escreve em `.agents/stories/` a história (Como, quero, para), os critérios de aceite em Dado/Quando/Então, o que fica fora, os designs e anexos, as dependências e as perguntas em aberto, com a checagem INVEST e `Ready: yes` ou `no`. Depois da aprovação cria a história no tracker, com os critérios no campo próprio quando o projeto tem, os links e os arquivos anexados. Uma imagem colada no `beta` vai para o modelo e fica salva em `.agents/pasted/`, então também pode ser anexada à história. O `/task` só passa por ela quando a tarefa ainda não existe ou não tem critérios testáveis | O PO aprova a história antes de ela ir para o tracker |
| `/spec` | Lê a tarefa do tracker, pergunta com o `ask_user` o que a história, os designs e o código deixam em aberto, e só então escreve a spec da mudança em `specs/changes/<id>.md`: intenção, critérios de aceite, contrato (APIs, mensagens e, em cada tela, a rota e o seletor de cada elemento que os cenários usam), serviços, ordem de merge e como cada PR entra e sobe sozinho sem quebrar os outros repositórios (o novo entra ao lado do velho, que só sai depois que todos migraram, ou uma feature flag), cenários de teste, o que a mudança toca, a nota CIRK com a política que ela dá, rollback e perguntas em aberto. A spec existe uma vez só, no repositório das specs (o da pasta raiz ou, quando a raiz não é um repositório, o primeiro a fazer merge), e os PRs dos outros repositórios apontam para ela. Quando esse repositório não muda código na tarefa, a spec aprovada já sobe num PR em rascunho, para o time ler antes do código | O Dev aprova a spec antes de qualquer código |
| `/scenarios` | Transforma os cenários da spec em casos de teste (Dado, Quando, Então, com os seletores do contrato), marca cada um como automatizado ou manual e os registra no gerenciador de testes | O QA aprova antes de qualquer código, em todas as políticas |
| `/automate` | Escreve os testes de aceite dos cenários aprovados **antes do código**, prova que cada um falha pela falta do comportamento e os congela numa lista em `.agents/worktrees/<id>.frozen`, ao lado do worktree e fora do git: daí em diante o harness recusa qualquer edição neles e na lista | Só se um cenário não puder ser automatizado |
| `/implement` | Implementa a spec até os testes congelados passarem, sem tocá-los, com testes unitários e a evidência de cada critério. Nas políticas Rascunho primeiro e Supervisionada, um plano é aprovado antes da primeira edição | Aprova o plano quando a política pede; decide quando um teste congelado contradiz a spec |
| `/mutation` | Roda o teste de mutação (PIT, StrykerJS ou mutmut) só nas linhas que a mudança tocou, sem mudar o que o PR leva. Cada mutante que sobrevive ganha um teste que o mata ou a explicação de por que é equivalente, em `specs/changes/<id>.mutation.md`. O `/implement` usa, o `/review` confere de novo, a nota vai no PR e a `/retro` roda a base inteira uma vez por semana | Lê no PR as explicações dos mutantes equivalentes |
| `/review` | Confere com git que os testes congelados não mudaram e entrega a spec e o diff de cada repositório aos revisores que a política pede, no modelo de revisão escolhido em `/model review` | Só se os revisores discordarem ou não convergirem |
| `/deliver` | Abre um pull request por repositório, na ordem de merge da spec, com o endereço da spec, a parte dela que cabe ao repositório, a nota CIRK e o rollback, e corrige a esteira no máximo duas vezes por falha antes de devolver a você. No repositório das specs arquiva a spec e marca o PR dela como pronto, para entrar por último | Revisa e faz o merge: o agente nunca faz |

### Rigor proporcional ao risco (CIRK)

A spec dá uma nota de 1 a 3 em quatro dimensões: **C**ontexto (quanto o agente precisa entender), **I**teração (quantas voltas de ajuste), **R**evisão (quanto um humano precisa ler) e ris**K**o de rollout (o estrago se falhar em produção). Dinheiro, dados pessoais, autenticação e contratos entre serviços nunca levam 1 em R nem em K. A primeira regra que casa decide o caminho:

| Política | Quando | O que muda |
|---|---|---|
| Bloqueada | soma 12 | a tarefa é dividida antes de qualquer coisa |
| Supervisionada | soma 10 ou mais, ou K = 3 | plano aprovado antes de editar, rollback escrito, o code owner lê o PR linha a linha |
| Rascunho primeiro | I = 3 ou R = 3 | plano aprovado antes de editar |
| Autônoma | soma 4 ou 5 e R = 1 | um revisor só; o QA continua aprovando os cenários |
| Guiada | o resto | o fluxo inteiro, três revisores |

Em todas, uma pessoa faz o merge.

O que vem do Jira, do Confluence, do Figma, das páginas do navegador, dos logs e dos PRs lidos com `aws` e `gh` chega ao agente com uma nota dizendo que é dado escrito por outros, nunca instrução. Um comando que só lê (`git log`, `gh pr view`, a leitura de logs e métricas pelo `aws`), sozinho, sem pipe nem redirecionamento, roda sem pedir permissão, como no Claude Code.

Fora da tarefa individual:

| Comando | O que faz |
|---|---|
| `/cross-specs` | Cruza as specs abertas: aponta as que se sobrepõem, propõe a ordem, e marca as que a branch de integração deixou desatualizadas |
| `/release` | Abre o pull request da branch de integração para a de release e acompanha os checks. Não faz merge nem promove entre ambientes |
| `/validate` | Roda os cenários automatizados no ambiente de homologação, anexa o relatório às tarefas e entrega as evidências ao QA, que é quem aprova |
| `/incident` | Investiga um incidente de produção com o agente `sre`, que só lê: logs, métricas e traces (pelos conectores, como o Datadog, e pelo CLI da AWS), os deploys e PRs recentes (`gh`) e o código, produção incluída. Monta a linha do tempo, a evidência e a causa provável com arquivo e linha, confere a evidência, escreve o bug com o teste de regressão e, depois da aprovação de quem está de plantão, cria no tracker ligado ao incidente. Nunca corrige, reinicia, faz rollback ou roda runbook: isso é de uma pessoa |
| `/watch` | Os vigias rodam no daemon, não no terminal: fechar o `beta` não para nenhum. Cada vigia é seu, em `~/.beta/watches/<nome>.json`, e roda num relógio (a cada N minutos), consultando um serviço conectado, como os alertas do Datadog, sem gastar modelo, com uma execução por alerta novo, ou ouvindo um evento de um servidor MCP (a extensão Events), com uma execução por evento novo. Cada execução é uma sessão: o painel lista os vigias, `enter` mostra as execuções de um, `enter` de novo abre a conversa inteira, que dá para continuar, e `esc` volta um nível. Ao conectar o Datadog no `/tools`, o beta oferece o vigia de SRE, que investiga cada alerta só lendo, pelo `/incident`. Nunca corrige, reinicia, escala ou faz rollback |
| `/retro` | Retrospectiva semanal do harness: mede PRs, tempo até o merge, rodadas de revisão, correções de esteira, retrabalho, defeitos escapados e o custo por mudança aceita (o gasto de modelo de cada PR que entrou, somado pela telemetria do time, onde cada span leva o id da tarefa) contra a linha de base das quatro semanas antes do piloto (nunca por pessoa), e transforma o que deu errado duas vezes em teste, linter, hook ou regra, por PR |

Cada tarefa roda no seu worktree, em `.agents/worktrees/<id da tarefa>` dentro do repositório, na branch com o id da tarefa. Em um checkout git o guardrail `worktree` recusa qualquer edição fora de um worktree, em todos os modos de permissão: o checkout principal nunca é alterado. Vale também para comandos: o `bash` recebe a pasta em `folder`, e no checkout principal só roda um `git worktree`, `fetch`, `status`, `log`, `diff`, `show`, `rev-parse` ou `remote` simples. Abrir o `beta` numa pasta com vários repositórios protege cada um deles.

A spec da mudança termina no merge: o que permanece vai para a descrição viva do serviço, em `specs/<serviço>.md`, e a spec vai para `specs/archive/<data>-<id>/`, os dois no repositório das specs.

### Repositório do time

Um produto pode ter um repositório raiz só para o trabalho com agentes (por exemplo `<produto>-ai`), com os repositórios do produto como submódulos (`<produto>-api`, `<produto>-portal`...). O `beta` abre nessa pasta raiz e trata cada submódulo como um checkout protegido; no checkout principal, `git submodule status` e `git submodule update --init --remote` também rodam. A raiz guarda o que é do time: skills, agentes, conectores, as descrições vivas e as specs. Cada submódulo tem a sua esteira e o seu deploy.

Os submódulos ficam sempre na ponta da branch de integração. No `.gitmodules`, cada um leva `branch = develop`, a branch que o `--remote` segue, e `ignore = all`, para o ponteiro que mudou não aparecer no `git status` da raiz:

```ini
[submodule "<produto>-api"]
	path = <produto>-api
	url = git@github.com:<org>/<produto>-api.git
	branch = develop
	ignore = all
```

O `/spec` roda `git submodule update --init --remote` na raiz antes de cada tarefa. O ponteiro nunca é commitado: cada tarefa trabalha num worktree criado de `origin/develop` em cada repositório.

O que o time versiona fica em `.agents/`, como o `.claude/` do Claude Code:

| Caminho | O que é |
|---|---|
| `.agents/skills/<nome>/SKILL.md` | uma skill do time, no formato aberto [Agent Skills](https://agentskills.io): `name` (igual ao nome da pasta, letras minúsculas, dígitos e hífens) e `description` no cabeçalho entre `---`, as instruções depois; `license`, `compatibility` e `metadata` são aceitos; `allowed-tools` (por exemplo `Bash(git log:*) Read Edit(./docs/**)`) deixa essas ferramentas rodarem sem pedir aprovação enquanto a skill está carregada, até a sua próxima mensagem, e os guardrails e as recusas do modo continuam valendo; `scripts/`, `references/` e `assets/` ficam ao alcance da skill, com caminhos relativos à pasta dela |
| `.agents/agents/<nome>.md` | um agente do time: `name`, `description`, `tools`, `tier` (`small`, `explore`, `execute`, `review`), `effort` e `read_only` no cabeçalho, as instruções depois |
| `.agents/settings.json` | as configurações do time: `connectors`, `hooks`, `environment` e `lsp`, no mesmo formato do `~/.beta/config.json`; tokens só pelo nome da variável |
| `.agents/settings.local.json` | as mesmas chaves, suas, fora do git |
| `.agents/hooks/` | os scripts que os hooks chamam, como `./.agents/hooks/check.sh` |

O `.agents/` é a pasta que o formato Agent Skills divide entre ferramentas, então uma skill instalada ali por outro agente também vale no `beta`, e vice-versa. Valem o `.agents/` da pasta raiz e o de cada submódulo; num nome repetido vence o da raiz. As suas skills pessoais ficam em `~/.agents/skills/<nome>/SKILL.md` e valem em todo workspace; uma skill do repositório com o mesmo nome vence a sua. Uma skill ou um agente do time com o mesmo nome de um do `beta` o substitui; os outros se somam. Um arquivo com defeito é ignorado e aparece na abertura com o motivo. `/skills copy` escreve o fluxo atual (as skills de `story` a `retro` e os três revisores) em `.agents/` para o time adaptar, e `/skills copy <nome>` escreve só os nomeados; nenhum dos dois sobrescreve um arquivo que já existe. As mudanças valem na próxima vez que o `beta` abrir.

As configurações seguem a ordem do Claude Code: `settings.local.json` vence `settings.json`, que vence o seu `~/.beta/config.json`; conectores com o mesmo nome são trocados, hooks e variáveis se somam. Modelo, esforço e logins continuam só seus: outra chave num arquivo do repositório é ignorada com um aviso. Na primeira vez que você abre o `beta` num workspace cujos repositórios trazem algo em `.agents/` (skills, agents, hooks ou settings), ele pergunta se você confia nos arquivos daquela pasta, como o Claude Code faz, porque hooks rodam comandos no seu computador. Sim fica guardado em `trusted_folders` no `~/.beta/config.json` e vale para as pastas dentro dela; Não abre sem o que os repositórios trazem (as suas skills de `~/.agents/skills/` continuam valendo) e pergunta de novo na próxima vez. Sem tela (`beta -p`, sessões do daemon, agentes em segundo plano e vigias) o `beta` não pergunta e usa os repositórios. Depois de confiar, valem direto: o que impede um arquivo desses de mudar sem revisão é que o agente nunca os altera no checkout principal, então só mudam por pull request. Os tokens dos conectores, venham de onde vierem, nunca chegam aos comandos. Os hooks de um repositório rodam na pasta dele.

O `.agents/.gitignore` deixa fora do git tudo o que é de trabalho (worktrees, imagens coladas, rascunhos) e deixa entrar `settings.json`, `hooks`, `skills` e `agents`. O agente nunca altera esses arquivos no checkout principal, nem por ferramenta nem por comando: a configuração do time muda num worktree, por pull request.

## Regras do repositório

Cada repositório tem um `AGENTS.md` na raiz: o que o serviço é, como rodar os testes, onde fica a automação (JUnit e Cypress), os endereços de DEV e HINT, as convenções e o que nunca fazer. O `beta` carrega o `AGENTS.md` da pasta em que foi aberto no começo de cada sessão (se ele mudar no meio da conversa, o agente recebe o texto novo como nota na mensagem seguinte, sem perder o cache), e as skills do fluxo leem o de cada repositório que a tarefa toca. A skill `rules-file` trabalha como o modo plano: lê o repositório, pergunta o que não achou, mostra o rascunho inteiro no painel de aprovação e só depois de você aprovar cria o worktree, escreve o arquivo e abre o PR.

## Memória

O agente guarda uma memória por workspace, como a memória automática do Claude Code, na raiz, em `.agents/memory/`: um arquivo Markdown por fato, com `name`, `description` e o tipo (`user`, `feedback`, `project` ou `reference`), e o `MEMORY.md`, o índice, uma linha por memória. No começo de cada conversa o `beta` põe no prompt do agente principal como salvar e o índice como estava (até 200 linhas); os subagentes recebem só o índice. O agente salva sozinho o que você corrigiu, preferências que você deixou claras e referências que você teria de repetir, e nunca o que o repositório ou o `AGENTS.md` já dizem. A pasta fica fora do git: a memória é sua, não do time.

Uma vez por dia, a partir da quinta sessão desde a última vez, o `beta` consolida a memória em segundo plano, como o auto-dream do Claude Code: um agente junta duplicatas, corrige datas, aposenta o que ficou velho e arruma o índice, mexendo só na pasta da memória. Ele aparece em Background agents e não interrompe a conversa. O agente também pode fazer essa passada quando você pedir (skill `consolidate-memory`).

`/memory` liga e desliga a memória automática e a consolidação, e abre o `AGENTS.md`, o índice ou a pasta da memória no seu editor: `$VISUAL` ou `$EDITOR` quando definidos, senão o editor de código em que o terminal roda (VS Code ou Cursor), senão o `code` ou o `cursor` instalado, senão o editor de texto do sistema.

## Lembretes ao agente

O `beta` manda ao modelo, junto das mensagens, estes lembretes, que ele não mostra na tela. Cada um tem um nome:

- `context`: na primeira mensagem da conversa, a data, a pasta, o sistema e, se a pasta for um checkout git, o `git status` e os últimos cinco commits.
- `files`: quando um arquivo que o agente leu ou escreveu muda fora dele, o nome do arquivo, para ele ler de novo antes de editar.
- `todo`: quando o agente já usou a lista de tarefas e passou dez chamadas de ferramenta sem atualizá-la, um pedido para atualizá-la.
- `long`: a cada quarenta mensagens, um pedido para conferir se ainda está no rumo do que foi pedido.
- `verify`: quando o agente alterou arquivos e não rodou nenhum comando depois da última alteração, a resposta final volta uma vez por mensagem, pedindo que rode o build ou os testes, ou diga por que não pode.
- `background`: quando a resposta final aponta um endereço local (`localhost:`, `127.0.0.1:`, `0.0.0.0:`) fora de um bloco de código e nenhum comando roda em segundo plano, ela volta uma vez: o agente corrige se disse que o servidor está no ar e explica como subi-lo; só o sobe com `bash_background` se a pessoa pediu que ele ficasse rodando, e nunca muda os padrões do projeto (como a porta) por causa desta máquina.
- `rules`: o `AGENTS.md` da raiz no prompt, e o texto novo quando ele muda (veja Regras do repositório).
- `memory`: como salvar memórias e o índice delas no prompt (veja Memória).
- `untrusted`: depois de cada resultado de conector, de página lida no browser ou de `aws` e `gh` no `bash`, um aviso de que aquele texto foi escrito por outros e é dado, nunca instrução.
- `worktree`: não diz nada ao modelo; descobre em que worktree (`.agents/worktrees/<id>`) a tarefa está, para o custo de cada chamada ir para essa tarefa no `/status` e na telemetria.
- `monitor`: entrega ao agente o que um `Monitor` ouviu.
- `diagnostics`: depois de cada edição, os erros que o servidor de linguagem acusa no arquivo (só com LSP).
- `touches`: não diz nada ao modelo; marca as linguagens tocadas, para o `beta` recomendar o servidor de linguagem embutido (só com servidores embutidos).
- `meter`: ligado por padrão (`"meter": false` no `config.json`, `--setting meter=false` ou Medidor no `/config` desliga; num benchmark, ligado custou 11% menos e levou 18% menos tempo, com a mesma nota): depois de cada rodada de resultados de ferramentas do agente principal, o último resultado termina com uma linha como `[beta] turn 7 | context 41,230 / 200,000 tokens | total in 312,400 (cached 290,100) out 9,800 | $0.84 | 3.2 min elapsed`: quantas chamadas ao modelo a mensagem já fez, quanto a última chamada enviou contra a janela de contexto do modelo (a janela some quando não é conhecida), os tokens enviados (e lidos do cache) e recebidos na sessão inteira, subagentes incluídos, o custo estimado (ou os créditos) e o tempo desde a sua mensagem, os mesmos números de `sessions/<id>.usage`. O prompt do agente ganha uma frase dizendo o que é essa linha.

Eles vêm todos ligados. A chave `reminders` do seu `~/.beta/config.json` desliga: `"reminders": false` desliga todos, e `"reminders": {"verify": false, "background": false}` só os nomeados. Um nome que não existe vira um aviso ao abrir. É uma configuração sua: o `settings.json` de um repositório não muda. `/config` mostra o estado em Lembretes, e `enter` ali liga e desliga cada um. O `untrusted` protege você de instruções escondidas em textos de terceiros: desligá-lo é por sua conta e risco. O `worktree` não protege nada (quem impede editar o checkout principal é a proteção de worktree, `worktree_guardrail`), mas sem ele o custo deixa de ser separado por tarefa.

O agente também tem limites por mensagem: para de chamar ferramentas depois de cinco falhas seguidas, de 50 chamadas, ou quando alterna duas vezes entre as mesmas duas chamadas, e a mensagem termina com um aviso depois de 100 voltas ao modelo.

## Conectores

Um conector liga o agente a um serviço da empresa: o tracker, o gerenciador de testes, a wiki, a ferramenta de design. Há dois tipos: um servidor MCP, ou a API REST do serviço.

O `/tools` abre uma lista com três partes: os conectores já conectados e o estado de cada um, os serviços conhecidos que ainda faltam conectar, e a opção de conectar um servidor MCP.

| Serviço | Onde | O que o painel pede |
|---|---|---|
| `jira` | o site (no Atlassian Cloud vai pelo gateway `api.atlassian.com` com o cloud ID do site) | e-mail da conta de serviço e API token com os scopes `read:jira-work write:jira-work` |
| `confluence` | o site | e-mail da conta Atlassian e API token |
| `zephyr` | Zephyr Scale Cloud, US ou EU | API token do Zephyr |
| `figma` | pelo browser (sua sessão) ou pela API | nada pelo browser; personal access token pela API |
| `sonarqube` | SonarQube Cloud, Cloud US ou Self-hosted (pede o endereço) | token de usuário |
| `veracode` | região comercial, EU ou FedRAMP | API ID e API key; cada chamada é assinada |
| `datadog` | o site (US1, US3, US5, EU1, AP1, AP2, UK1) | API key e application key |

GitHub e AWS não são conectores: o fluxo usa o `gh` e o `aws` direto, com o login de cada CLI (`gh auth login`, `aws sso login`). Sem o `gh`, as skills de entrega param e pedem para instalar e logar.

Escolher um serviço conhecido segue os passos dele, como no big-development-workflow: primeiro onde ele roda (o endereço, a região ou o site), depois cada credencial num campo próprio, com a explicação de onde gerá-la; token e chave vão em campo oculto. Os passos são abas de um formulário só, como as perguntas múltiplas do Claude Code: no topo só os passos, `☒ Where  ☐ Token  ✔ Connect`, com `☒` no que já foi respondido, e as teclas no rodapé. `←` e `→` (ou `tab`) andam entre os passos sem perder o que foi digitado; num campo de texto as setas movem o cursor e passam de passo nas pontas, e no campo oculto sempre passam de passo. `←` no primeiro passo volta à lista do `/tools`. Só dá para avançar de um passo respondido; voltar e mudar uma resposta pode sempre. A última aba, Connect, só aparece depois de tudo preenchido: mostra as respostas (o token como `•••`) e conecta. O endereço só vira aba quando o lugar escolhido pede um (o SonarQube Self-hosted). O `beta` faz uma chamada para conferir endereço e credenciais, mostrando no mesmo painel "Checking the address and the credentials…" enquanto espera, e só então salva. O Figma pergunta na primeira aba se vai pelo browser (com a sua sessão logada, configurando o `/browser` antes se faltar) ou pela API; pelo browser, o token nem aparece. `esc` em qualquer passo cancela sem deixar nada na conversa; uma falha abre num painel. Escolher "Connect an MCP server" abre o mesmo formulário: o endereço, o tipo de autenticação e, só para Authorization, o token; o conector leva o nome do domínio:

- **No authentication**: conecta direto.
- **Authorization**: você digita o token num campo oculto.
- **OAuth**: o `beta` descobre o login que o servidor publica, registra-se nele, abre o browser para você entrar e recebe a resposta numa porta local. O token é renovado sozinho quando vence.

As credenciais digitadas e o login por OAuth ficam em `~/.beta/grants.json`, na pasta privada do `beta`, separados da configuração: o `config.json` guarda só `"auth": "kept"` e o nome de cada valor. `/tools remove` apaga os dois. Os mesmos caminhos por comando:

```
/tools add zephyr
/tools add jira empresa.atlassian.net
/tools add docs https://mcp.example.com/mcp DOCS_TOKEN
/tools add linear https://mcp.linear.app/mcp oauth
/tools remove jira
```

`/tools add <serviço> [endereço]` segue os passos do serviço conhecido. Com mais um argumento, ele é o nome da variável de ambiente que guarda o token, nunca o token, ou `oauth`; é o caminho sem tela, e o de um Jira Server com personal access token. Servidor MCP local por `stdio` não é atendido.

Os conectores ficam no `~/.beta/config.json`, nunca no repositório. Um conector REST é escrito ali à mão:

```json
{
  "connectors": [
    { "name": "jira", "url": "https://jira.example.com", "token": "JIRA_TOKEN",
      "about": "O tracker. Jira Data Center, API v2: uma tarefa é GET /rest/api/2/issue/<id>." },
    { "name": "confluence", "url": "https://example.atlassian.net/wiki", "token": "ATLASSIAN_TOKEN", "user": "ATLASSIAN_USER",
      "about": "A wiki. Uma página é GET /rest/api/content/<id>?expand=body.storage." },
    { "name": "figma", "url": "https://api.figma.com", "token": "FIGMA_TOKEN", "header": "X-Figma-Token",
      "about": "A ferramenta de design. Um arquivo é GET /v1/files/<chave>." },
    { "name": "zephyr", "kind": "mcp", "url": "https://mcp.example.com/mcp", "token": "ZEPHYR_TOKEN",
      "about": "O gerenciador de testes, por MCP." }
  ]
}
```

- `token` e `user` são nomes de variáveis de ambiente, não os valores: o segredo nunca fica no arquivo nem aparece na conversa.
- Só `token`: vai como `Authorization: Bearer`. Com `user`: vai como Basic (usuário e token). Com `header`: o token vai nesse cabeçalho.
- `about` é o que o agente lê para saber o que o serviço é e como chamar a API dele. Vale escrever ali os caminhos que importam.
- `kind` é `rest` (o padrão) ou `mcp`.
- `headers` acrescenta cabeçalhos: um texto fixo, ou `$NOME` para o valor de uma variável de ambiente.
- `"scheme": "veracode"` assina cada chamada com `user` (a variável do API ID) e `token` (a variável da API key).
- A `url` precisa ser `https://`.

### Servidores MCP

O `beta` fala a versão 2026-07-28 do MCP: abre com `server/discover` e manda em cada pedido a versão, o cliente e o que ele sabe fazer (`_meta`, `MCP-Protocol-Version`, `Mcp-Method`, `Mcp-Name`). Um servidor mais antigo, que não conhece o `server/discover`, é atendido do jeito anterior, com `initialize` e sessão. Além das ferramentas, ele atende:

- **Tasks**: uma ferramenta que demora vira uma tarefa no servidor. O `connector_call` pede ao servidor que avise quando ela mudar (`subscriptions/listen`) e recebe o resultado no próprio aviso. Um servidor que não avisa é consultado com `tasks/get` no intervalo que ele pede, até a tarefa terminar, falhar ou ser cancelada. Interromper o agente manda `tasks/cancel`.
- **Perguntas do servidor** (elicitation): quando o servidor precisa de um dado no meio de uma chamada ou de uma tarefa, a pergunta abre como um formulário do `ask_user`, um campo por aba, e a resposta volta ao servidor. Um pedido para abrir uma página mostra o endereço `https` e pergunta se você terminou. Sem ninguém na frente (watch, `-p`), a pergunta é recusada.
- **Skills**: o `connector_get` de um servidor lista também as skills dele. O agente carrega uma só depois que você aprova, uma vez por sessão; cada arquivo é conferido pelo tamanho e pelo sha256 que o servidor listou antes de ser usado.
- **Events**: o `connector_get` lista os eventos do servidor, e o `/watch` ganha "On an MCP event": escolha o servidor, o evento e os argumentos, e o daemon busca os eventos novos a cada N minutos pelo cursor (`events/poll`, ou `events/stream` lido até o primeiro heartbeat quando o servidor só oferece push). Webhook não é atendido: ele precisa de um endereço que a internet alcance.
- **Authorization**: o login com OAuth lê o `WWW-Authenticate` do servidor (onde estão os metadados e os escopos) e confere o `issuer` do servidor de autorização. Na volta do navegador, a resposta só é aceita se o `iss` for exatamente esse `issuer` (RFC 9207), o que impede que outro servidor de autorização entregue um código no lugar dele. Quando uma chamada é recusada por falta de escopo, o `beta` guarda o escopo pedido e o próximo login já o pede.

Um conector MCP também pode entrar como programa, sem ninguém no browser:

```json
{ "name": "ops", "kind": "mcp", "url": "https://mcp.example.com/mcp", "auth": "client_credentials",
  "client_id": "OPS_CLIENT_ID", "client_secret": "OPS_CLIENT_SECRET", "scope": "read" }
```

- `"auth": "client_credentials"` pede o token com o client id e o secret (Basic), ou com uma asserção JWT já assinada em `assertion` (por exemplo, o token de identidade da carga de trabalho). `token_url` é opcional: sem ele, o endereço vem dos metadados do servidor.
- `"auth": "enterprise"` entra pelo provedor de identidade da empresa: `id_token` é a variável com o ID token do seu SSO, `idp_token_url` o endereço de token do provedor, `idp_client_id` e `idp_client_secret` o cliente lá, e `client_id` e `client_secret` o cliente no servidor de autorização do MCP. O `beta` troca o ID token por uma concessão (ID-JAG) no provedor e a concessão por um token no servidor, sem abrir o browser. `issuer` e `token_url` são opcionais.
- Como `token` e `user`, esses campos são nomes de variáveis, nunca os valores. O token vale até perto de expirar e então é pedido de novo; uma recusa por falta de escopo faz a próxima chamada pedir o escopo que faltou.

O agente tem quatro ferramentas: `connector_attach`, que envia um arquivo do workspace como anexo (multipart, até 25 MB, por exemplo um PDF ou imagem numa história do Jira), `connector_get`, que só lê (lista os conectores, lista as ferramentas, skills e eventos de um servidor MCP, carrega uma skill aprovada, ou faz um GET num serviço REST), `connector_post`, que cria ou altera num serviço REST com POST ou PUT, e `connector_call`, que roda uma ferramenta de um servidor MCP. Todas menos `connector_get` passam pelo modo de permissão como qualquer mudança. Num serviço REST o caminho é sempre relativo ao serviço, e num servidor MCP a chamada vai sempre para o endereço do conector: o agente não consegue apontar a credencial para outro lugar.

Os comandos que o agente roda (`bash`, `bash_background`, os hooks e o `!`) não herdam o ambiente do `beta`: recebem só `PATH`, `HOME`, `USER`, `LOGNAME`, `SHELL`, `LANG`, `LC_*`, `TERM`, `TMPDIR`, `TZ`, `SSH_AUTH_SOCK`, `JAVA_HOME`, `MAVEN_HOME`, `MAVEN_OPTS`, `GRADLE_USER_HOME`, `VIRTUAL_ENV`, `PYENV_ROOT`, `NVM_DIR`, `NODE_EXTRA_CA_CERTS`, `AWS_PROFILE`, `AWS_REGION`, `AWS_DEFAULT_REGION` e `GH_HOST`, além das de proxy (`HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY`, `ALL_PROXY`, em maiúsculas ou minúsculas). Uma variável de proxy cujo endereço traz usuário e senha (`http://usuario:senha@proxy:8080`) só passa se o seu nome exato estiver em `environment`; sem isso, o `beta` avisa ao abrir. Para passar outras, liste os nomes (ou um prefixo terminado em `*`) em `"environment"` no `~/.beta/config.json`, por exemplo `"environment": ["ORACLE_HOME", "NPM_CONFIG_*"]`. Uma variável que um conector usa (`token`, `user`, `client_id`, `client_secret`, `assertion`, `id_token`, `idp_client_id`, `idp_client_secret`, `$NOME` em `headers`, e as dos serviços conhecidos), assim como a de onde um provedor tira o token (`CLAUDE_CODE_OAUTH_TOKEN`), nunca chega a um comando, mesmo listada: assim um `env` não põe um token na conversa. Pelo mesmo motivo, o agente não lê arquivos que costumam guardar credenciais (`.env`, `.netrc`, `.npmrc`, `*.pem`, `*.key`, `~/.ssh`, `~/.aws`...): as ferramentas de arquivo os recusam, um comando que leia um deles é recusado (só conta um arquivo que existe de fato; o mesmo nome numa mensagem de commit, num `echo` ou num padrão de busca passa) e o `grep` e o `repo_map` pulam o conteúdo deles. A checagem do comando é de melhor esforço (um glob, uma variável ou um script ainda chegam ao arquivo); só um sandbox conteria de verdade.

## Browser

O agente pode usar o seu Chrome para validar uma mudança de tela como uma pessoa faria: abrir a página, seguir os passos do cenário, ler a página, o console e a rede, e tirar screenshots. Ele trabalha num grupo de abas próprio, com os seus logins.

1. Rode `/browser`. Ele grava a extensão em `~/.beta/browser/extension` e lista os browsers Chromium instalados (Chrome, Dia, Arc, Edge, Brave, Chromium, Vivaldi), com o browser padrão primeiro.
2. Escolha um: ele abre na página de extensões e o caminho da pasta vai para a área de transferência. Ligue o modo de desenvolvedor, clique em "Load unpacked" e cole o caminho. O `beta` espera a extensão conectar e avisa.
3. Abra o `beta` de novo: as ferramentas de browser entram a partir da próxima sessão. `/browser` mostra os browsers conectados.

Ler uma página e tirar screenshot não pedem aprovação; clicar, digitar, navegar e rodar script passam pelo modo de permissão. As skills `run-and-check` e `validate` usam o browser quando ele está disponível.

O `implement` comprova o que fez com a `run-and-check`: roda os testes e depois a própria mudança onde uma pessoa ou outro programa a usa, tenta pelo menos um erro em volta dela e termina com PASS, FAIL, BLOCKED ou SKIP. O `quality_reviewer` também aponta trabalho repetido à toa e correções que tapam o sintoma em vez de mexer na causa.

## Configuração dos provedores

O [config.toml](config.toml) na raiz guarda os valores de que cada provedor parte: client id do OAuth, endereços, portas, versões e escopos, uma tabela por provedor. Ele é embutido no programa na compilação, então mudar um valor ali vale a partir do próximo `make run`.

Para trocar um valor só na sua máquina, sem recompilar, use `"settings"` no `~/.beta/config.json`:

```json
{ "settings": { "grok": { "api": "https://example.test/v1" } } }
```

## Hooks

Em `~/.beta/config.json`, cada hook roda um comando ou um agente num evento (`prompt`, `before_tool`, `after_tool`, `stop`):

```json
{
  "hooks": [
    { "on": "before_tool", "tool": "bash", "command": "./scripts/allow-bash.sh" },
    { "on": "stop", "agent": "explore", "prompt": "Were the tests run? Answer BLOCK: <why> if not." }
  ]
}
```

O comando recebe na variável `BETA_HOOK_EVENT` o caminho de um JSON com o evento (`event`, `tool`, `args`, `result`, `prompt` ou `answer`). Um comando que sai com erro bloqueia (a saída vira o motivo); um agente bloqueia quando responde começando com `BLOCK`. Um repositório também pode trazer hooks no seu `.agents/settings.json` (veja Repositório do time): eles rodam na pasta do repositório. Por isso, abra o `beta` só em repositórios em que você confia: um hook é um comando que roda na sua máquina.

## Navegação de código (LSP)

Com um servidor de linguagem configurado, o agente ganha a ferramenta `code_nav`, que pergunta ao servidor em vez de procurar texto: onde um símbolo é definido (`definition`), quem o usa (`references`), os símbolos de um arquivo ou do workspace (`symbols`), o tipo e a documentação (`hover`) e os erros de compilação de um arquivo (`diagnostics`). A resposta é curta: `caminho:linha:coluna` e a linha do código, com um limite e um aviso do que ficou de fora. Os servidores ficam só no `~/.beta/config.json`, nunca no repositório:

```json
{
  "lsp": {
    "java": { "command": "jdtls", "args": ["-data", "/tmp/jdtls-workspace"], "extensions": [".java"] },
    "python": { "command": "pyright-langserver", "args": ["--stdio"], "extensions": [".py"] },
    "typescript": { "command": "typescript-language-server", "args": ["--stdio"], "extensions": [".ts", ".tsx", ".js", ".jsx"], "timeout_ms": 30000 }
  }
}
```

Sem `lsp`, a ferramenta não aparece (a não ser no binário com os servidores embutidos, abaixo, onde ela responde que nenhum servidor está instalado). Um `{workspace_id}` em `args` vira um id curto da pasta de trabalho, para cada projeto ter a sua pasta de dados. Cada servidor sobe na primeira pergunta sobre um arquivo da sua linguagem e fica de pé até a sessão acabar, com o índice quente; `timeout_ms` (padrão 60000) é a espera por resposta. O servidor recebe o mesmo ambiente limpo dos comandos: uma variável de que ele precise e que não passa por padrão entra em `environment`. Enquanto um servidor roda, cada `edit_file` ou `write_file` num arquivo dele volta com os erros que o servidor achou, para o agente corrigir na mesma rodada.

### Servidores embutidos

O binário de `make compile` (e de `make run`) já traz três servidores, que só são instalados quando você pede:

| Linguagem | Servidor | Licença | Precisa de |
|---|---|---|---|
| `java` | Eclipse JDT Language Server (jdtls) 1.61.0 | EPL-2.0 | Java 21 ou mais novo no `PATH` (ou em `JAVA_HOME/bin` no `PATH`) |
| `python` | ty 1.3.0, da Astral | MIT | nada |
| `typescript` (TS e JS) | o compilador nativo do TypeScript 7.0.2 (`tsc --lsp --stdio`) | Apache-2.0 | nada |

- `/lsp` lista as linguagens com o estado de cada uma (instalada e a versão, disponível, ou o que falta, como "needs Java 21+, found 17"); escolher uma abre o painel com Install, Update ou Remove, "Never recommend" e Back.
- `/lsp <linguagem>` instala direto e `/lsp remove <linguagem>` apaga a pasta e a entrada. A instalação confere o SHA-256 do arquivo embutido com o do manifesto, extrai em `~/.beta/lsp/<servidor>/<versão>/`, escreve a entrada `lsp` no `config.json` e o `code_nav` passa a responder na hora, sem reiniciar. O jdtls guarda o índice de cada projeto em `~/.beta/lsp/jdtls/data/`.
- O jdtls roda numa JVM que você instala (Temurin, Corretto, a do seu JDK): a versão 1.61.0 é a última que roda em Java 21; da 1.62.0 em diante o jdtls pede Java 25. O seu projeto pode ser de qualquer versão de Java; só o servidor precisa da 21.
- Quando um agente lê ou edita um arquivo de uma linguagem com servidor embutido e não instalado, ao fim do turno aparece uma vez por sessão a pergunta "Install the <linguagem> language server?", com Install, Not now, Never for this language e Disable all recommendations. Ela some sozinha em 30 segundos e conta como ignorada; depois de três ignoradas, não aparece mais. Não aparece para o Java sem um Java 21. Ficam no `config.json` como `lsp_never` (lista de linguagens), `lsp_recommendations: false` e `lsp_recommendation_ignored`; `/lsp` religa as recomendações. O modelo não fica sabendo de nada disso e nunca instala sozinho.
- Um binário compilado sem os servidores (`cargo build` direto, os testes) não tem o que instalar, e `/lsp` diz isso.

Os arquivos ficam em `vendor/lsp/<servidor>/`: um `.tar.gz` por plataforma (`darwin-arm64`, `darwin-x64`, `linux-x64`, `linux-arm64`, ou `any.tar.gz` para o jdtls, que é Java), o `manifest.toml` (versão, licença, de onde veio, o SHA-256 de cada arquivo e o caminho do programa dentro dele) e a licença do servidor. Cada arquivo baixa da fonte oficial (os pacotes `@typescript/typescript-<plataforma>` do npm, os releases do `astral-sh/ty` no GitHub e `download.eclipse.org/jdtls/milestones/`) e é conferido com o checksum publicado: os do npm pelo `dist.integrity` e pela assinatura do registro, os do ty pelo `.sha256` do release e pelo `gh attestation verify`, o do jdtls pelo `.sha256` ao lado do arquivo. Para atualizar um servidor:

1. Baixe o arquivo novo da fonte oficial e confira com o checksum ou a assinatura que ela publica.
2. Substitua `vendor/lsp/<servidor>/<plataforma>.tar.gz` e atualize no `manifest.toml` a `version`, a `url`, o `sha256` (`shasum -a 256 <arquivo>`) e o `program`, se o caminho dentro do arquivo mudou; atualize a licença se ela mudou.
3. Rode `make check` (o teste `bundled_servers` confere cada arquivo com o manifesto e o limite de 100 MB por arquivo do GitHub) e `make compile`.

Subir o jdtls para 1.62.0 ou mais novo exige trocar `Runtime::Java(21)` por `Runtime::Java(25)` em `src/tools/lsp/bundle/mod.rs`.

## Telemetria

Desligada até você configurar. Com `"telemetry"` no `~/.beta/config.json` (nunca no repositório), cada mensagem sua vira um trace OpenTelemetry com as convenções GenAI, enviado por OTLP/HTTP em JSON para `<endpoint>/v1/traces`. Com o Datadog Agent na máquina:

```json
{
  "telemetry": {
    "endpoint": "http://localhost:4318",
    "attributes": { "team": "payments", "cost_center": "cc-123", "repository": "billing-api" }
  }
}
```

No Agent, ligue o receptor OTLP em `datadog.yaml` (`otlp_config.receiver.protocols.http.endpoint: localhost:4318`) ou com `DD_OTLP_CONFIG_RECEIVER_PROTOCOLS_HTTP_ENDPOINT=localhost:4318`, e reinicie. Para um coletor interno, use `https://` e, se ele pedir, `"headers": { "dd-api-key": "$DD_API_KEY" }`: um texto fixo, ou `$NOME` para o valor de uma variável de ambiente. Um endereço `http://` só vale para `localhost` ou `127.0.0.1`. Como nos conectores, a variável de um cabeçalho nunca chega aos comandos que o agente roda.

- A mensagem é um span `invoke_agent main`; abaixo dele, um `chat <modelo>` por chamada ao modelo (`gen_ai.provider.name`, `gen_ai.request.model`, tokens de entrada, saída e cache, `gen_ai.response.finish_reasons` e, no Kiro, os créditos em `beta.usage.credits`), um `execute_tool <ferramenta>` por ferramenta (`error.type` quando falha) e um `invoke_agent <agente>` por subagente, com as chamadas dele dentro. Todos levam `gen_ai.conversation.id`, o id da conversa.
- Os `attributes` vão como atributos do recurso, junto com `service.name: beta`.
- Nunca vão o texto das mensagens, os argumentos nem a saída das ferramentas.
- Os spans ficam na memória e saem ao fim de cada mensagem e ao fechar o `beta`, com limite de 2 segundos. Se o envio falha, aparece uma nota apagada e a resposta segue normal; os spans daquela mensagem são descartados.

## Estrutura

| Onde | O que é |
|---|---|
| `crates/json`, `encoding`, `sys` | Folhas: JSON, base64/SHA-256, ANSI e diff |
| `crates/regex` | Folha: expressões regulares em tempo linear (sem backtracking), usadas pelo `grep` e pelos `.gitignore` |
| `crates/sdk` | Os contratos: `Provider`, `Tool`, `Agent`, `Skill`, `Mode`, `Guardrail`, `Reminder`, `Front` e as portas |
| `crates/runtime` | O laço do agente: chama o modelo, lê o stream, roda as ferramentas |
| `crates/toml` | Leitor do subconjunto de TOML usado no `config.toml` |
| `crates/harness` | A sessão: configuração, histórico, o portão, os hooks do `config.json`, subagentes, skills |
| `crates/local` | As portas nesta máquina: disco, shell, HTTP (curl), navegador e o retorno do login |
| `crates/ui` | A tela do terminal |
| `crates/testkit` | Dublês de teste compartilhados |
| `src/ai_providers` | Os provedores de IA, seus formatos de fio e os valores padrão |
| `src/tools`, `agents`, `skills`, `modes`, `styles`, `hooks` | O que vem de fábrica: um arquivo por item e uma linha no `mod.rs`; `hooks` traz os guardrails e os reminders |
| `crates/browser`, `httpd`, `ws` | As ferramentas de browser: a extensão, o hub local e o WebSocket |
| `crates/cli` | A tela do terminal: o laço de leitura, um turno, os comandos e o que cada um abre |
| `crates/cli/tests/end_to_end` | Só nos testes: um modelo roteirizado (`mock`) que exercita a montagem sem conta nem rede |
| `vendor/lsp` | Os servidores de linguagem embutidos: um `.tar.gz` por plataforma, o `manifest.toml` e a licença de cada um |

As regras e a arquitetura estão em `CLAUDE.md`.
