# Modelos locais

Modelos que rodam no próprio Mac, em Rust e na GPU, sem internet e sem crate externa. Só há suporte a Macs com Apple silicon; em outro sistema tudo compila e responde com um erro que diz isso.

| Crate | O que faz |
|---|---|
| `apple` | a única que chama o sistema: a GPU (Metal) e o alto-falante (AudioToolbox). Todo `unsafe` fica em `objc.rs`, `gpu/metal.rs` e `audio/queue.rs` |
| `speech` | a voz: a pronúncia do português do Brasil e a rede que vira som |

`core/crates/rules/tests/local.rs` guarda as regras desta pasta: as camadas, onde pode haver `unsafe`, nenhum comentário (nem nos `.metal`) e arquivos de até 300 linhas.

## A voz

`speech::parts` transforma um texto em sons, em partes do tamanho que a voz aceita de uma vez, e `Voice::say` transforma cada parte em amostras a 24 kHz.

1. `portuguese/said.rs` escreve por extenso o que se lê diferente do que se escreve: números, dinheiro, datas, horas, siglas e endereços (`numbers.rs`, `calendar.rs`).
2. `letters.rs` junta as letras em sons, `nuclei.rs` acha os ditongos e a sílaba forte, e `sounds.rs` escreve cada som no alfabeto que a voz conhece.
3. `portuguese/lexicon/` guarda o que a regra não alcança: palavras inteiras (`whole.tsv`) e quais `e` e `o` são abertos ou fechados. Uma pronúncia errada se corrige ali.
4. `kokoro/` roda a rede: lê os sons, decide a duração de cada um, o tom e a força, e gera a onda. Os cálculos estão em `kernels/*.metal`.

## Créditos

- A rede segue a arquitetura do Kokoro-82M, de hexgrad, e usa os pesos dele convertidos pela comunidade MLX, ambos sob a Apache License 2.0: <https://huggingface.co/hexgrad/Kokoro-82M>. Os pesos não ficam no repositório; `<nome> voice download` os baixa e confere a soma de cada arquivo.
- O Kokoro deriva do StyleTTS 2, de Yinghao Aaron Li e outros, sob a licença MIT: <https://github.com/yl4579/StyleTTS2>.
- As regras de pronúncia foram escritas aqui.
