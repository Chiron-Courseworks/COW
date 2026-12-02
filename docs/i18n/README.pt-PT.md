<div align="center">
<pre>
 ██████╗ ██████╗ ██╗    ██╗
██╔════╝██╔═══██╗██║    ██║
██║     ██║   ██║██║ █╗ ██║
██║     ██║   ██║██║███╗██║
╚██████╗╚██████╔╝╚███╔███╔╝
 ╚═════╝ ╚═════╝  ╚══╝╚══╝ 
</pre>
</div>

<div align="center">

*Compressed Open Weights: guarde os pesos de modelos sem perdas, restaure os bytes exatos ou envie-os diretamente para a GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Início rápido](#quick-start)** • **[Instalação](#install)** • **[CLI](#command-line)** • **[Biblioteca](#library)** • **[Direto para a GPU](#direct-to-gpu)** • **[Benchmarks](#benchmarks)** • **[Contribuir](#contributing)** • **[Licença](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • **Português (Portugal)** • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Todos os idiomas](../languages.md)

</div>

<a id="introduction"></a>

## Introdução

Os ficheiros de pesos de modelos são grandes, e uma máquina que mantém vários checkpoints,
fine-tunes e variantes quantizadas gasta a maior parte do disco em bytes que se repetem ou que
transportam pouca informação. O COW (Compressed Open Weights) é uma biblioteca Rust e uma
ferramenta de linha de comandos, `cowctl`, que guarda esses ficheiros num armazenamento compacto
endereçado por conteúdo e os devolve **byte a byte**.

- **Sem perdas.** Todos os ficheiros restaurados a partir do armazenamento são idênticos ao
  ficheiro que entrou. O hash BLAKE3 do ficheiro completo é registado na ingestão e verificado
  em cada restauro e em cada stream.
- **Apenas local.** Um armazenamento é uma diretoria de ficheiros simples. O COW não abre
  ligações de rede e não descarrega nada.
- **Falha fechada.** Um blob em falta, um segmento corrompido, uma soma de verificação inválida
  ou uma divergência de hash é um erro, nunca uma substituição silenciosa. Um restauro escreve
  num ficheiro ou diretoria temporária e só a move para o destino depois da verificação.
- **Sem necessidade de cópia extraída.** Os mesmos bytes verificados podem ser enviados em stream
  para um consumidor (`cowctl tree-cat`, ou a API de streaming em Rust), para que um motor de
  inferência carregue os pesos diretamente na memória da GPU sem antes gravar no disco uma cópia
  descomprimida.

<a id="highlights"></a>

## Destaques

- Deduplicação exata de tensores idênticos entre ficheiros, checkpoints e modelos.
- Separação em planos de bytes e codificação entrópica (rANS) conscientes do dtype para BF16,
  F16, F32 e outros dtypes de vários bytes; codificação com modelação de contexto para matrizes BF16.
- Funciona com qualquer ficheiro: os ficheiros safetensors são divididos por tensor, tudo o resto
  (GGUF, JSON, tokenizers, texto) é guardado como um único segmento.
- Árvores de diretorias completas, incluindo ligações simbólicas e permissões, como a estrutura
  de uma cache do Hugging Face.
- Ingestão e restauro em paralelo com um orçamento de memória configurável.
- Fluxo de extrair, editar, reempacotar e libertar para cópias de trabalho.
- API de streaming que verifica cada segmento antes de os seus bytes serem emitidos.
- Um plugin de formato de carregamento para o vLLM (`--load-format cow`) construído sobre o
  caminho de streaming.

<a id="quick-start"></a>

## Início rápido

```bash
# 1. Compilar
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Ingerir uma árvore de diretorias (uma pasta de modelos, uma cache do Hugging Face, o que for)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Inspecionar o que está guardado
cowctl "$STORE" tree-ls my-models

# 4. Enviar em stream um ficheiro guardado e compará-lo com o original
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Extrair a árvore completa (cada ficheiro é verificado antes de ser movido para o destino)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

A ingestão apenas lê a origem; nunca a modifica nem a remove. Apague os originais por si quando
estiver satisfeito com o armazenamento, ou use `tree-release` numa cópia extraída para a remover
novamente depois de verificada face ao armazenamento.

<a id="install"></a>

## Instalação

Requer uma toolchain Rust estável.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Para usar o COW noutro projeto Rust, dependa do crate `cow` em `crates/cow`.

O plugin do vLLM é Python simples:

```bash
pip install ./python
```

Consulte [Direto para a GPU](../direct-to-gpu.md) para instalar o plugin sem pip.

<a id="command-line"></a>

## Linha de comandos

`cowctl <store-dir> <command> <args...>`

| Comando | Finalidade |
|---|---|
| `tree-ingest <name> <dir>` | guarda uma árvore de diretorias |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | reconstrói uma árvore, opcionalmente de forma parcial |
| `tree-cat <name> <relpath>` | envia um ficheiro guardado para o stdout |
| `tree-ls <name>` | lista ficheiros e ligações simbólicas |
| `tree-has <name>` | termina com 0 quando a árvore está guardada, 4 caso contrário |
| `tree-status <dest>` | estado clean / modified / repacked de uma árvore extraída |
| `tree-repack <dest>` | guarda as edições feitas a uma árvore extraída |
| `tree-release <dest>` | elimina uma árvore extraída que está guardada em segurança |
| `file-ingest <name> <path>` | guarda um único ficheiro |
| `file-extract <name> <dest-dir>` | restaura um único ficheiro |

Códigos de saída: 0 sucesso, 1 erro, 3 recusado, 4 não guardado. Referência completa:
[docs/cli.md](../cli.md).

<a id="library"></a>

## Biblioteca

```rust
use cow::{ExtractOpts, Store};
use std::path::Path;

fn main() -> cow::Result<()> {
    let store = Store::open("/path/to/store")?;
    store.ingest_tree("my-models", Path::new("/path/to/models"))?;
    store.extract_tree("my-models", Path::new("/path/to/restored"), ExtractOpts::default())?;
    Ok(())
}
```

O crate expõe também a ingestão, extração, reempacotamento e libertação de ficheiros individuais,
os equivalentes para árvores completas, streaming verificado (`stream_tree_file`,
`stream_safetensors`) e descoberta apenas do cabeçalho (`safetensors_header`). Consulte
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## Direto para a GPU

Um motor de inferência normalmente lê os ficheiros de pesos do disco, o que significa que o
armazenamento comprimido tem primeiro de ser descomprimido numa segunda cópia completa. Em
alternativa, o COW pode enviar em stream os bytes verificados de cada ficheiro, pela ordem do
ficheiro, um tensor de cada vez, para o que quer que os carregue no dispositivo. Nada é extraído,
o disco não é usado duas vezes e o arranque a frio não espera por uma etapa de descompressão.

O repositório inclui um plugin do vLLM que faz isto:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

O guia passo a passo, a receita em Rust para outros motores e uma tabela de resolução de
problemas estão em [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## Como funciona

1. **Segmentação.** Um ficheiro safetensors é dividido no seu cabeçalho, em cada tensor e em
   quaisquer bytes de preenchimento ou finais. Os tensores com mais de 16 MiB são cortados em
   blocos nos limites das linhas. Um ficheiro que não seja safetensors é um único segmento sem tipo.
2. **Deduplicação exata.** Cada segmento é processado com BLAKE3. Um segmento já presente no
   armazenamento (mesmos bytes, mesmo dtype) não é escrito de novo, entre ficheiros e entre árvores.
3. **Separação em planos.** Os dtypes de vários bytes são separados em planos de bytes, de modo
   que os campos de baixa entropia (expoentes de BF16 e F32) fiquem separados dos bits ruidosos
   da mantissa.
4. **Codificação entrópica.** Os planos são codificados com um codificador rANS de tabela estática
   de quatro vias ou mantidos como bytes armazenados. As matrizes BF16 usam um modelo de contexto:
   o plano do expoente é codificado por intervalo de escala por linha e o plano do sinal e da
   mantissa por valor do expoente.
5. **Verificação.** Os blobs têm uma soma de verificação, os manifestos têm uma soma de
   verificação, cada segmento descodificado é comparado com o seu hash registado e cada ficheiro
   restaurado ou enviado em stream é comparado com o seu hash BLAKE3 do ficheiro completo.
   Detalhes: [docs/format.md](../format.md).

<a id="benchmarks"></a>

## Benchmarks

A poupança depende do conteúdo. Resultados típicos sem perdas por dtype: os pesos BF16 poupam
cerca de 34%, FP8 (E4M3) cerca de 17-18%, os checkpoints F32 cerca de 19%, os ficheiros FP4
empacotados e quantizados em GGUF cerca de 3-5%, e os tensores partilhados entre checkpoints são
guardados uma só vez. Uma coleção mista de várias centenas de GB, em que muitos modelos partilham
tensores, poupou cerca de 29% no total. Método, ressalvas e comandos de reprodução:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## Modelo de segurança

- As origens são abertas apenas para leitura durante a ingestão.
- Toda a escrita no armazenamento ou num destino passa por um ficheiro temporário que é
  sincronizado com fsync e movido para o destino; em caso de falha, nada fica para trás.
- A extração recusa-se a escrever num destino não vazio.
- A libertação e o reempacotamento recusam-se a atuar quando não conseguem provar que o
  armazenamento contém os bytes em causa, e indicam qual o ficheiro que os travou.
- Os caminhos das árvores e os destinos das ligações simbólicas são validados; as ligações têm de
  ser relativas e permanecer dentro da árvore, e os nós de dispositivo, sockets e fifos são rejeitados.
- Os streams só são válidos se a chamada devolver sucesso. Um consumidor tem de descartar tudo o
  que recebeu quando o stream reporta um erro.
- Não há acesso à rede nem descarregamento automático de coisa alguma.

<a id="documentation"></a>

## Documentação

| Documento | Conteúdo |
|---|---|
| [docs/format.md](../format.md) | estrutura do armazenamento, manifestos, registos de árvores, versionamento |
| [docs/cli.md](../cli.md) | referência do `cowctl` |
| [docs/library.md](../library.md) | API Rust |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | construção de arranques direto para a GPU |
| [docs/benchmarks.md](../benchmarks.md) | resultados e reprodução |
| [docs/languages.md](../languages.md) | traduções |

<a id="contributing"></a>

## Contribuir

Issues e pull requests são bem-vindos. Mantenha as alterações pequenas e focadas, adicione testes
que usem apenas dados sintéticos e garanta que `cargo fmt`, `cargo clippy` e a suite de testes
passam. Não inclua pesos de modelos reais nem dados privados em testes, issues ou pull requests.

<a id="license"></a>

## Licença

Licenciado em dupla licença, AGPL-3.0-only ou uma licença comercial (consulte
[LICENSE](../../LICENSE) e [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. As licenças comerciais são emitidas através da
Chiron Courseworks (https://chironcourseworks.com).
