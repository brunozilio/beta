# Agência de marketing

O time de marketing do agente de terminal (`cli/`): agentes e skills de conteúdo, criação e mídia paga. Ele é nativo, como o [fluxo de desenvolvimento](../development-workflow/README.md): vem compilado dentro do `<name>`, sem nada a instalar. Peça o trabalho em linguagem natural; a conversa principal faz o papel do atendimento e carrega a skill `agency`, que diz quem faz o quê.

## O que ele oferece

| Tipo | Itens |
|---|---|
| Conteúdo | agentes `content_strategist`, `social_media`, `copy_editor`, `seo_analyst`, `researcher`; skills `client-onboarding`, `content-flow`, `content-calendar`, `captions-and-scripts`, `humanize-copy`, `social-publishing`, `seo-audit`, `trend-research` |
| Criação | agentes `art_director`, `video_editor`, `creative_director`; skills `art-direction`, `video-direction`, `video-delivery` |
| Mídia paga | agentes `media_strategist`, `ad_copywriter`, `policy_reviewer`, `results_analyst`, `media_finance`, `ad_operator`; skills `paid-media`, `ad-testing`, `ad-creative`, `ad-policy`, `ad-orders`, `ad-results`, `ad-economics` |
| Operação | skills `agency`, `agency-setup`, `agency-retro` |

Um repositório ou a pessoa que tiver uma skill ou um agente com o mesmo nome em `.agents/` substitui o da agência.

## Onde fica cada coisa

`skills/<nome>/SKILL.md` e `agents/<nome>.md` são os textos, `src/team.rs` os lista e `offer()`, em `src/lib.rs`, os entrega ao programa.
