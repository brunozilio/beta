# Modelos locais

Modelos que rodam no próprio Mac, em Rust e na GPU, sem internet e sem crate externa. Só há suporte a Macs com Apple silicon; em outro sistema tudo compila e responde com um erro que diz isso.

| Crate | O que faz |
|---|---|
| `apple` | a única que chama o sistema: a GPU (Metal), o alto-falante e o microfone com cancelamento de eco (AudioToolbox). Todo `unsafe` fica em `objc.rs`, `gpu/metal.rs`, `audio/queue.rs` e `audio/unit.rs` |
| `speech` | a voz e a audição: a pronúncia do português do Brasil, a rede que vira som e a rede que transcreve o que se diz |
| `think` | o modelo de linguagem: lê o arquivo GGUF, roda as 40 camadas na GPU, separa o texto em tokens e monta o prompt do chat |

`core/crates/rules/tests/local.rs` guarda as regras desta pasta: as camadas, onde pode haver `unsafe`, nenhum comentário (nem nos `.metal`) e arquivos de até 300 linhas.

## A voz

`speech::parts` transforma um texto em sons, em partes do tamanho que a voz aceita de uma vez, e `Voice::say` transforma cada parte em amostras a 24 kHz.

1. `portuguese/said.rs` escreve por extenso o que se lê diferente do que se escreve: números, dinheiro, datas, horas, siglas e endereços (`numbers.rs`, `calendar.rs`).
2. `letters.rs` junta as letras em sons, `nuclei.rs` acha os ditongos e a sílaba forte, e `sounds.rs` escreve cada som no alfabeto que a voz conhece.
3. `portuguese/lexicon/` guarda o que a regra não alcança: palavras inteiras (`whole.tsv`) e quais `e` e `o` são abertos ou fechados. Uma pronúncia errada se corrige ali.
4. `kokoro/` roda a rede: lê os sons, decide a duração de cada um, o tom e a força, e gera a onda. Os cálculos estão em `kernels/*.metal`.

## A audição

`Ear::hear` transcreve amostras a 16 kHz; `Turns` acha onde cada fala começa e termina, e `Shrink` leva o som do microfone de 24 kHz para 16 kHz.

1. `hearing/mel.rs` calcula o espectro em escala mel, na CPU.
2. `hearing/encoder.rs` e `block.rs` rodam o codificador Conformer na GPU (`kernels/hear.metal`): a redução por convoluções, 24 blocos com atenção de posição relativa e a convolução de cada canal.
3. `hearing/predictor.rs` decide as palavras na CPU, pela busca gulosa do TDT: a rede de predição (duas LSTM) e a junta, que dá a palavra e quantos quadros pular.
4. `hearing/turns.rs` mede a força do som contra o ruído de fundo: começa uma fala depois de 80 ms acima dele e termina depois de 700 ms de silêncio; enquanto a voz fala, pede mais força, para o eco que sobrar não contar como fala.

O microfone e o alto-falante passam pela mesma unidade de processamento de voz do macOS (`apple::audio::Duplex`), que tira do microfone o som que sai do alto-falante. Falar por cima da resposta a interrompe.

## O modelo de linguagem

`Model::open` carrega o Qwen4-35B-A3B quantizado (UD-Q4_K_M, em dois arquivos GGUF) na GPU; `Model::feed` passa tokens pelas camadas e devolve os logits, e `Model::reply` gera a resposta, aproveitando o que já foi lido quando o novo prompt continua o anterior.

1. `gguf.rs` lê o cabeçalho dos arquivos e cada tensor sob demanda; `weights.rs` põe as matrizes na GPU, junta as que são lidas juntas e reorganiza as de 8 bits para leituras alinhadas.
2. `kernels/quant.metal` multiplica direto sobre os formatos quantizados (Q8_0, Q4_K, Q5_K, Q6_K, IQ4_XS, IQ4_NL, BF16, F32), arredondando cada peso para meia precisão como o Splash faz.
3. Cada camada mistura os quatro fluxos do resíduo (`mix.rs`), roda a atenção linear com regra delta (`gdn.rs`, 30 camadas) ou a atenção completa com cache de 8 bits (`attend.rs`, 10 camadas) e a mistura de 256 especialistas, 8 por token mais um compartilhado (`experts.rs`). A camada 1 recebe ainda os n-gramas do token (`ple.rs`), lidos do disco.
4. `tokens/` é o BPE de bytes com a divisão do texto do modelo, e `chat/` monta o prompt como o template do modelo e lê de volta texto e chamadas de ferramenta.

O resultado foi conferido contra o Splash: com os mesmos tokens, a escolha gulosa coincide em 193 de 195 posições, e as que diferem são quase empates, da mesma ordem que duas execuções do próprio Splash.

## Créditos

- A rede segue a arquitetura do Kokoro-82M, de hexgrad, e usa os pesos dele convertidos pela comunidade MLX, ambos sob a Apache License 2.0: <https://huggingface.co/hexgrad/Kokoro-82M>. Os pesos não ficam no repositório; `<nome> voice download` os baixa e confere a soma de cada arquivo.
- O Kokoro deriva do StyleTTS 2, de Yinghao Aaron Li e outros, sob a licença MIT: <https://github.com/yl4579/StyleTTS2>.
- A audição segue a arquitetura do Parakeet TDT 0.6B v3, da NVIDIA, sob a licença CC-BY-4.0: <https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3>, com os pesos convertidos pela comunidade MLX. Como os da voz, `<nome> voice download` os baixa e confere.
- O modelo de linguagem é o Qwen4-35B-A3B, da equipe Qwen, sob a Apache License 2.0, na quantização UD-Q4_K_M da Unsloth: <https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF>. `<nome> model download` baixa os arquivos e confere a soma de cada um.
- O cálculo segue o do Splash, sob a Apache License 2.0, tomado como referência de resultado; os formatos quantizados são os do ggml/llama.cpp, sob a licença MIT: <https://github.com/ggml-org/llama.cpp>.
- As regras de pronúncia foram escritas aqui.
