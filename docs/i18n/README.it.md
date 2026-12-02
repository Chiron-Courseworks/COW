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

*Compressed Open Weights: archivia i pesi dei modelli senza perdita, ripristina i byte esatti oppure trasmettili direttamente alla GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Avvio rapido](#quick-start)** • **[Installazione](#install)** • **[CLI](#command-line)** • **[Libreria](#library)** • **[Direttamente alla GPU](#direct-to-gpu)** • **[Benchmark](#benchmarks)** • **[Contribuire](#contributing)** • **[Licenza](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • **Italiano** • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Tutte le lingue](../languages.md)

</div>

<a id="introduction"></a>

## Introduzione

I file dei pesi dei modelli sono grandi, e una macchina che conserva più checkpoint, fine-tune e
varianti quantizzate spende la maggior parte del disco in byte che si ripetono o che portano poca
informazione. COW (Compressed Open Weights) è una libreria Rust e uno strumento da riga di
comando, `cowctl`, che archivia quei file in un archivio compatto indirizzato per contenuto e li
restituisce **byte per byte**.

- **Senza perdita.** Ogni file ripristinato dall'archivio è identico al file che vi è entrato.
  L'hash BLAKE3 dell'intero file viene registrato all'ingest e verificato a ogni ripristino e a
  ogni stream.
- **Solo locale.** Un archivio è una directory di file semplici. COW non apre connessioni di rete
  e non scarica nulla.
- **Fail closed.** Un blob mancante, un segmento corrotto, un checksum errato o una discordanza di
  hash è un errore, mai una sostituzione silenziosa. Un ripristino scrive in un file o in una
  directory temporanea e la rinomina al suo posto solo dopo la verifica.
- **Nessuna copia estratta necessaria.** Gli stessi byte verificati possono essere trasmessi a un
  consumatore (`cowctl tree-cat`, oppure l'API di streaming Rust) in modo che un motore di
  inferenza carichi i pesi direttamente nella memoria della GPU senza scrivere prima su disco una
  copia decompressa.

<a id="highlights"></a>

## Punti salienti

- Deduplicazione esatta di tensori identici tra file, checkpoint e modelli.
- Suddivisione in piani di byte e codifica entropica (rANS) consapevoli del dtype per BF16, F16,
  F32 e altri dtype multibyte; codifica a modello di contesto per le matrici BF16.
- Funziona con qualsiasi file: i file safetensors sono suddivisi per tensore, tutto il resto
  (GGUF, JSON, tokenizer, testo) è archiviato come un unico segmento.
- Interi alberi di directory, inclusi link simbolici e permessi, come la struttura di una cache
  Hugging Face.
- Ingest e ripristino paralleli con un budget di memoria configurabile.
- Flusso di estrazione, modifica, riconfezionamento e rilascio per le copie di lavoro.
- API di streaming che verifica ogni segmento prima che i suoi byte vengano emessi.
- Un plugin di formato di caricamento vLLM (`--load-format cow`) costruito sul percorso di
  streaming.

<a id="quick-start"></a>

## Avvio rapido

```bash
# 1. Compilare
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Eseguire l'ingest di un albero di directory (una cartella di modelli, una cache Hugging Face, qualsiasi cosa)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Ispezionare ciò che è archiviato
cowctl "$STORE" tree-ls my-models

# 4. Trasmettere un file archiviato e confrontarlo con l'originale
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Estrarre l'intero albero (ogni file viene verificato prima di essere rinominato al suo posto)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

L'ingest legge soltanto la sorgente; non la modifica né la rimuove mai. Elimina gli originali tu
stesso quando sei soddisfatto dell'archivio, oppure usa `tree-release` su una copia estratta per
rimuoverla di nuovo dopo che è stata confrontata con l'archivio.

<a id="install"></a>

## Installazione

Richiede una toolchain Rust stabile.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Per usare COW da un altro progetto Rust, dipendi dal crate `cow` in `crates/cow`.

Il plugin vLLM è semplice Python:

```bash
pip install ./python
```

Vedi [Direttamente alla GPU](../direct-to-gpu.md) per installare il plugin senza pip.

<a id="command-line"></a>

## Riga di comando

`cowctl <store-dir> <command> <args...>`

| Comando | Scopo |
|---|---|
| `tree-ingest <name> <dir>` | archivia un albero di directory |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | ricostruisce un albero, anche parzialmente |
| `tree-cat <name> <relpath>` | trasmette un file archiviato su stdout |
| `tree-ls <name>` | elenca file e link simbolici |
| `tree-has <name>` | esce con 0 se l'albero è archiviato, altrimenti con 4 |
| `tree-status <dest>` | stato clean / modified / repacked di un albero estratto |
| `tree-repack <dest>` | archivia le modifiche fatte a un albero estratto |
| `tree-release <dest>` | elimina un albero estratto che è archiviato in modo sicuro |
| `file-ingest <name> <path>` | archivia un singolo file |
| `file-extract <name> <dest-dir>` | ripristina un singolo file |

Codici di uscita: 0 successo, 1 errore, 3 rifiutato, 4 non archiviato. Riferimento completo:
[docs/cli.md](../cli.md).

<a id="library"></a>

## Libreria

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

Il crate espone anche ingest, estrazione, riconfezionamento e rilascio di singoli file, gli
equivalenti per interi alberi, lo streaming verificato (`stream_tree_file`, `stream_safetensors`)
e la scoperta basata solo sull'header (`safetensors_header`). Vedi
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## Direttamente alla GPU

Un motore di inferenza normalmente legge i file dei pesi dal disco, il che significa che
l'archivio compresso deve prima essere decompresso in una seconda copia completa. COW può invece
trasmettere i byte verificati di ogni file, nell'ordine del file, un tensore alla volta, a ciò che
li carica sul dispositivo. Nulla viene estratto, il disco non viene usato due volte e l'avvio a
freddo non attende alcuna fase di decompressione.

Il repository include un plugin vLLM che fa questo:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

La procedura passo per passo, la ricetta Rust per altri motori e una tabella di risoluzione dei
problemi si trovano in [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## Come funziona

1. **Segmentazione.** Un file safetensors viene suddiviso in header, ciascun tensore e gli
   eventuali byte di padding o finali. I tensori più grandi di 16 MiB vengono tagliati in blocchi
   sui confini di riga. Un file che non è safetensors costituisce un unico segmento non tipizzato.
2. **Deduplicazione esatta.** Ogni segmento viene sottoposto a hash con BLAKE3. Un segmento già
   presente nell'archivio (stessi byte, stesso dtype) non viene scritto di nuovo, tra file e tra
   alberi.
3. **Suddivisione in piani.** I dtype multibyte vengono divisi in piani di byte in modo che i
   campi a bassa entropia (esponenti di BF16 e F32) siano separati dai bit rumorosi della
   mantissa.
4. **Codifica entropica.** I piani sono codificati con un codificatore rANS a tabella statica a
   quattro corsie oppure mantenuti come byte archiviati. Le matrici BF16 usano un modello di
   contesto: il piano degli esponenti è codificato per fascia di scala di riga e il piano di segno
   e mantissa per valore dell'esponente.
5. **Verifica.** I blob portano un checksum, i manifest portano un checksum, ogni segmento
   decodificato viene confrontato con il suo hash registrato e ogni file ripristinato o trasmesso
   viene confrontato con il suo hash BLAKE3 dell'intero file. Dettagli:
   [docs/format.md](../format.md).

<a id="benchmarks"></a>

## Benchmark

Il risparmio dipende dal contenuto. Risultati tipici senza perdita per dtype: i pesi BF16
risparmiano circa il 34%, FP8 (E4M3) circa il 17-18%, i checkpoint F32 circa il 19%, i file FP4
impacchettati e quantizzati GGUF circa il 3-5%, e i tensori condivisi tra checkpoint sono
archiviati una sola volta. Una raccolta mista di diverse centinaia di GB in cui molti modelli
condividono tensori ha risparmiato circa il 29% complessivo. Metodo, avvertenze e comandi di
riproduzione: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## Modello di sicurezza

- Le sorgenti vengono aperte in sola lettura durante l'ingest.
- Ogni scrittura nell'archivio o in una destinazione passa per un file temporaneo sottoposto a
  fsync e rinominato al suo posto; in caso di errore non resta nulla.
- L'estrazione rifiuta di scrivere in una destinazione non vuota.
- Rilascio e riconfezionamento rifiutano di agire quando non possono dimostrare che l'archivio
  contiene i byte in questione, e indicano quale file li ha fermati.
- I percorsi dell'albero e le destinazioni dei link simbolici sono validati; i link devono essere
  relativi e restare all'interno dell'albero, e i nodi di dispositivo, i socket e le fifo sono
  rifiutati.
- Gli stream sono validi solo se la chiamata restituisce successo. Un consumatore deve scartare
  tutto ciò che ha ricevuto quando lo stream segnala un errore.
- Non c'è accesso alla rete né download automatico di alcunché.

<a id="documentation"></a>

## Documentazione

| Documento | Contenuto |
|---|---|
| [docs/format.md](../format.md) | struttura dell'archivio, manifest, record degli alberi, versionamento |
| [docs/cli.md](../cli.md) | riferimento di `cowctl` |
| [docs/library.md](../library.md) | API Rust |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | costruzione di avvii direttamente alla GPU |
| [docs/benchmarks.md](../benchmarks.md) | risultati e riproduzione |
| [docs/languages.md](../languages.md) | traduzioni |

<a id="contributing"></a>

## Contribuire

Issue e pull request sono benvenute. Mantieni le modifiche piccole e mirate, aggiungi test che
usino solo dati sintetici e assicurati che `cargo fmt`, `cargo clippy` e la suite di test passino.
Non includere pesi di modelli reali o dati privati in test, issue o pull request.

<a id="license"></a>

## Licenza

Doppia licenza: AGPL-3.0-only oppure una licenza commerciale (vedi
[LICENSE](../../LICENSE) e [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Le licenze commerciali sono rilasciate tramite
Chiron Courseworks (https://chironcourseworks.com).
