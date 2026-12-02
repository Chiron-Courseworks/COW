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

*Compressed Open Weights (pesos abertos comprimidos): armazene os pesos de modelos sem perdas, restaure os bytes exatos ou transmita-os diretamente para a GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Início rápido](#quick-start)** • **[Instalação](#install)** • **[CLI](#command-line)** • **[Biblioteca](#library)** • **[Direto para a GPU](#direct-to-gpu)** • **[Benchmarks](#benchmarks)** • **[Contribuindo](#contributing)** • **[Licença](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • **Português (Brasil)** • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Todos os idiomas](../languages.md)

</div>

<a id="introduction"></a>

## Introdução

Arquivos de pesos de modelos são grandes, e uma máquina que mantém vários checkpoints, fine-tunes e variantes quantizadas gasta a maior parte do disco com bytes que se repetem ou que carregam pouca informação. O COW (Compressed Open Weights) é uma biblioteca Rust e uma ferramenta de linha de comando, `cowctl`, que guarda esses arquivos em um armazenamento compacto endereçado por conteúdo e os devolve **byte a byte**.

- **Sem perdas.** Todo arquivo restaurado do armazenamento é idêntico ao arquivo que entrou. O hash BLAKE3 do arquivo inteiro é registrado na ingestão e verificado em toda restauração e em todo stream.
- **Somente local.** Um armazenamento é um diretório de arquivos comuns. O COW não abre conexões de rede e não baixa nada.
- **Falha fechada.** Um blob ausente, um segmento corrompido, um checksum inválido ou uma divergência de hash é um erro, nunca uma substituição silenciosa. Uma restauração grava em um arquivo ou diretório temporário e só o renomeia para o destino depois da verificação.
- **Sem necessidade de cópia extraída.** Os mesmos bytes verificados podem ser transmitidos a um consumidor (`cowctl tree-cat` ou a API de streaming em Rust) para que um motor de inferência carregue os pesos diretamente na memória da GPU, sem antes gravar uma cópia descompactada no disco.

<a id="highlights"></a>

## Destaques

- Deduplicação exata de tensores idênticos entre arquivos, checkpoints e modelos.
- Divisão em planos de bytes conforme o dtype e codificação de entropia (rANS) para BF16, F16, F32 e outros dtypes multibyte; codificação com modelagem de contexto para matrizes BF16.
- Funciona com qualquer arquivo: arquivos safetensors são divididos por tensor, e todo o resto (GGUF, JSON, tokenizadores, texto) é armazenado como um único segmento.
- Árvores de diretórios inteiras, incluindo links simbólicos e permissões, como o layout de cache do Hugging Face.
- Ingestão e restauração em paralelo com orçamento de memória configurável.
- Fluxo de extração, edição, reempacotamento e liberação para cópias de trabalho.
- API de streaming que verifica cada segmento antes de emitir seus bytes.
- Um plugin de formato de carga para o vLLM (`--load-format cow`) construído sobre o caminho de streaming.

<a id="quick-start"></a>

## Início rápido

```bash
# 1. Compilar
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Ingerir uma árvore de diretórios (uma pasta de modelo, um cache do Hugging Face, qualquer coisa)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Inspecionar o que está armazenado
cowctl "$STORE" tree-ls my-models

# 4. Transmitir um arquivo armazenado e compará-lo com o original
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Extrair a árvore inteira (cada arquivo é verificado antes de ser renomeado para o destino)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

A ingestão apenas lê a origem; nunca a modifica nem a remove. Apague os originais por conta própria quando estiver satisfeito com o armazenamento, ou use `tree-release` em uma cópia extraída para removê-la novamente depois de conferi-la com o armazenamento.

<a id="install"></a>

## Instalação

Requer uma toolchain Rust estável.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Para usar o COW em outro projeto Rust, dependa do crate `cow` em `crates/cow`.

O plugin do vLLM é Python puro:

```bash
pip install ./python
```

Veja [Direto para a GPU](../direct-to-gpu.md) para instalar o plugin sem pip.

<a id="command-line"></a>

## Linha de comando

`cowctl <store-dir> <command> <args...>`

| Comando | Finalidade |
|---|---|
| `tree-ingest <name> <dir>` | armazena uma árvore de diretórios |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | reconstrói uma árvore, opcionalmente de forma parcial |
| `tree-cat <name> <relpath>` | transmite um arquivo armazenado para o stdout |
| `tree-ls <name>` | lista arquivos e links simbólicos |
| `tree-has <name>` | sai com 0 quando a árvore está armazenada, com 4 caso contrário |
| `tree-status <dest>` | estado clean / modified / repacked de uma árvore extraída |
| `tree-repack <dest>` | armazena as edições feitas em uma árvore extraída |
| `tree-release <dest>` | apaga uma árvore extraída que está armazenada com segurança |
| `file-ingest <name> <path>` | armazena um arquivo |
| `file-extract <name> <dest-dir>` | restaura um arquivo |

Códigos de saída: 0 sucesso, 1 erro, 3 recusado, 4 não armazenado. Referência completa: [docs/cli.md](../cli.md).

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

O crate também expõe ingestão, extração, reempacotamento e liberação de arquivos individuais, os equivalentes para árvores inteiras, streaming verificado (`stream_tree_file`, `stream_safetensors`) e descoberta somente de cabeçalho (`safetensors_header`). Veja [docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## Direto para a GPU

Um motor de inferência normalmente lê os arquivos de pesos do disco, o que significa que o armazenamento comprimido precisa primeiro ser desempacotado em uma segunda cópia completa. O COW pode, em vez disso, transmitir os bytes verificados de cada arquivo na ordem do arquivo, um tensor por vez, para o que quer que os envie ao dispositivo. Nada é extraído, o disco não é usado duas vezes e o boot a frio não espera por uma etapa de desempacotamento.

O repositório inclui um plugin do vLLM que faz isso:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

O passo a passo, a receita em Rust para outros motores e uma tabela de solução de problemas estão em [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## Como funciona

1. **Segmentação.** Um arquivo safetensors é dividido em seu cabeçalho, cada tensor e qualquer preenchimento ou bytes finais. Tensores maiores que 16 MiB são cortados em blocos nos limites de linha. Um arquivo que não é safetensors é um único segmento sem tipo.
2. **Deduplicação exata.** Cada segmento recebe um hash BLAKE3. Um segmento que já está no armazenamento (mesmos bytes, mesmo dtype) não é gravado de novo, nem entre arquivos nem entre árvores.
3. **Divisão em planos.** Dtypes multibyte são divididos em planos de bytes para que os campos de baixa entropia (os expoentes de BF16 e F32) fiquem separados dos bits ruidosos da mantissa.
4. **Codificação de entropia.** Os planos são codificados com um codificador rANS de tabela estática de quatro lanes ou mantidos como bytes armazenados. Matrizes BF16 usam um modelo de contexto: o plano de expoentes é codificado por faixa de escala de linha, e o plano de sinal e mantissa, por valor de expoente.
5. **Verificação.** Os blobs carregam um checksum, os manifestos carregam um checksum, cada segmento decodificado é comparado com seu hash registrado e cada arquivo restaurado ou transmitido é comparado com seu hash BLAKE3 do arquivo inteiro. Detalhes: [docs/format.md](../format.md).

<a id="benchmarks"></a>

## Benchmarks

A economia depende do conteúdo. Resultados típicos sem perdas por dtype: pesos BF16 economizam cerca de 34%, FP8 (E4M3) cerca de 17-18%, checkpoints F32 cerca de 19%, e arquivos FP4 empacotados e quantizados em GGUF cerca de 3-5%; tensores compartilhados entre checkpoints são armazenados uma única vez. Uma coleção mista de várias centenas de GB, na qual muitos modelos compartilham tensores, economizou cerca de 29% no total. Método, ressalvas e comandos de reprodução: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## Modelo de segurança

- As origens são abertas somente para leitura durante a ingestão.
- Toda gravação no armazenamento ou em um destino passa por um arquivo temporário que recebe fsync e é renomeado para o lugar; em caso de falha, nada fica para trás.
- A extração se recusa a gravar em um destino não vazio.
- A liberação e o reempacotamento se recusam a agir quando não conseguem provar que o armazenamento contém os bytes em questão, e informam qual arquivo os impediu.
- Os caminhos da árvore e os destinos de links simbólicos são validados; os links devem ser relativos e permanecer dentro da árvore, e nós de dispositivo, sockets e fifos são rejeitados.
- Os streams só são válidos se a chamada retornar sucesso. Um consumidor deve descartar tudo o que recebeu quando o stream relata um erro.
- Não há acesso à rede nem download automático de nada.

<a id="documentation"></a>

## Documentação

| Documento | Conteúdo |
|---|---|
| [docs/format.md](../format.md) | layout do armazenamento, manifestos, registros de árvore, versionamento |
| [docs/cli.md](../cli.md) | referência do `cowctl` |
| [docs/library.md](../library.md) | API Rust |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | construção de lançamentos direto para a GPU |
| [docs/benchmarks.md](../benchmarks.md) | resultados e reprodução |
| [docs/languages.md](../languages.md) | traduções |

<a id="contributing"></a>

## Contribuindo

Issues e pull requests são bem-vindos. Mantenha as mudanças pequenas e focadas, adicione testes que usem apenas dados sintéticos e garanta que `cargo fmt`, `cargo clippy` e a suíte de testes passem. Não inclua pesos de modelos reais nem dados privados em testes, issues ou pull requests.

<a id="license"></a>

## Licença

Licenciado em dupla licença: AGPL-3.0-only ou uma licença comercial (veja [LICENSE](../../LICENSE) e [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)). Copyright 2026 Matthew D. Murphy. As licenças comerciais são emitidas pela Chiron Courseworks (https://chironcourseworks.com).
