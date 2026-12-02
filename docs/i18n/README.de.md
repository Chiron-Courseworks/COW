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

*Compressed Open Weights: Modellgewichte verlustfrei speichern, die exakten Bytes wiederherstellen oder direkt auf die GPU streamen.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Schnellstart](#quick-start)** • **[Installation](#install)** • **[CLI](#command-line)** • **[Bibliothek](#library)** • **[Direkt auf die GPU](#direct-to-gpu)** • **[Benchmarks](#benchmarks)** • **[Mitwirken](#contributing)** • **[Lizenz](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • **Deutsch** • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Alle Sprachen](../languages.md)

</div>

<a id="introduction"></a>

## Einführung

Dateien mit Modellgewichten sind groß, und ein Rechner, der mehrere Checkpoints, Fine-Tunes und
quantisierte Varianten vorhält, verbraucht den Großteil seines Speicherplatzes für Bytes, die sich
wiederholen oder kaum Information tragen. COW (Compressed Open Weights) ist eine Rust-Bibliothek
und ein Kommandozeilenwerkzeug, `cowctl`, das diese Dateien in einem kompakten, inhaltsadressierten
Speicher ablegt und **Byte für Byte** wieder herausgibt.

- **Verlustfrei.** Jede aus dem Speicher wiederhergestellte Datei ist identisch mit der Datei, die
  hineingegangen ist. Der BLAKE3-Hash der gesamten Datei wird beim Einlesen aufgezeichnet und bei
  jeder Wiederherstellung und jedem Stream geprüft.
- **Nur lokal.** Ein Speicher ist ein Verzeichnis aus gewöhnlichen Dateien. COW öffnet keine
  Netzwerkverbindungen und lädt nichts herunter.
- **Fail-closed.** Ein fehlender Blob, ein beschädigtes Segment, eine falsche Prüfsumme oder eine
  Hash-Abweichung ist ein Fehler, niemals eine stillschweigende Ersetzung. Eine Wiederherstellung
  schreibt in eine temporäre Datei oder ein temporäres Verzeichnis und benennt sie erst nach der
  Verifikation an Ort und Stelle um.
- **Keine extrahierte Kopie nötig.** Dieselben verifizierten Bytes lassen sich an einen Verbraucher
  streamen (`cowctl tree-cat` oder die Rust-Streaming-API), sodass eine Inferenz-Engine Gewichte
  direkt in den GPU-Speicher laden kann, ohne zuvor eine entpackte Kopie auf die Platte zu
  schreiben.

<a id="highlights"></a>

## Highlights

- Exakte Deduplizierung identischer Tensoren über Dateien, Checkpoints und Modelle hinweg.
- Dtype-bewusste Aufteilung in Byte-Ebenen und Entropiecodierung (rANS) für BF16, F16, F32 und
  andere Mehrbyte-Dtypes; kontextmodellierte Codierung für BF16-Matrizen.
- Funktioniert mit jeder Datei: safetensors-Dateien werden pro Tensor aufgeteilt, alles andere
  (GGUF, JSON, Tokenizer, Text) wird als einzelnes Segment gespeichert.
- Ganze Verzeichnisbäume einschließlich Symlinks und Berechtigungen, etwa die Struktur eines
  Hugging-Face-Caches.
- Paralleles Einlesen und Wiederherstellen mit konfigurierbarem Speicherbudget.
- Workflow zum Extrahieren, Bearbeiten, Neupacken und Freigeben für Arbeitskopien.
- Streaming-API, die jedes Segment prüft, bevor seine Bytes ausgegeben werden.
- Ein vLLM-Ladeformat-Plugin (`--load-format cow`), das auf dem Streaming-Pfad aufbaut.

<a id="quick-start"></a>

## Schnellstart

```bash
# 1. Bauen
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Einen Verzeichnisbaum einlesen (einen Modellordner, einen Hugging-Face-Cache, beliebiges)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Prüfen, was gespeichert ist
cowctl "$STORE" tree-ls my-models

# 4. Eine gespeicherte Datei streamen und mit dem Original vergleichen
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Den gesamten Baum extrahieren (jede Datei wird vor dem Umbenennen an Ort und Stelle verifiziert)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Das Einlesen liest die Quelle nur; es verändert oder entfernt sie nie. Löschen Sie die Originale
selbst, sobald Sie mit dem Speicher zufrieden sind, oder verwenden Sie `tree-release` auf einer
extrahierten Kopie, um sie nach dem Abgleich mit dem Speicher wieder zu entfernen.

<a id="install"></a>

## Installation

Erfordert eine stabile Rust-Toolchain.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Um COW aus einem anderen Rust-Projekt zu nutzen, hängen Sie vom Crate `cow` in `crates/cow` ab.

Das vLLM-Plugin ist reines Python:

```bash
pip install ./python
```

Siehe [Direkt auf die GPU](../direct-to-gpu.md) für die Installation des Plugins ohne pip.

<a id="command-line"></a>

## Kommandozeile

`cowctl <store-dir> <command> <args...>`

| Befehl | Zweck |
|---|---|
| `tree-ingest <name> <dir>` | speichert einen Verzeichnisbaum |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | baut einen Baum wieder auf, optional teilweise |
| `tree-cat <name> <relpath>` | streamt eine gespeicherte Datei nach stdout |
| `tree-ls <name>` | listet Dateien und Symlinks auf |
| `tree-has <name>` | Exit-Code 0, wenn der Baum gespeichert ist, sonst 4 |
| `tree-status <dest>` | Zustand clean / modified / repacked eines extrahierten Baums |
| `tree-repack <dest>` | speichert Änderungen an einem extrahierten Baum |
| `tree-release <dest>` | löscht einen extrahierten Baum, der sicher gespeichert ist |
| `file-ingest <name> <path>` | speichert eine einzelne Datei |
| `file-extract <name> <dest-dir>` | stellt eine einzelne Datei wieder her |

Exit-Codes: 0 Erfolg, 1 Fehler, 3 abgelehnt, 4 nicht gespeichert. Vollständige Referenz:
[docs/cli.md](../cli.md).

<a id="library"></a>

## Bibliothek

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

Das Crate bietet außerdem Einlesen, Extrahieren, Neupacken und Freigeben einzelner Dateien, die
Entsprechungen für ganze Bäume, verifiziertes Streaming (`stream_tree_file`,
`stream_safetensors`) und die reine Header-Erkennung (`safetensors_header`). Siehe
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## Direkt auf die GPU

Eine Inferenz-Engine liest Gewichtsdateien üblicherweise von der Platte, wodurch der komprimierte
Speicher zuerst in eine zweite vollständige Kopie entpackt werden muss. COW kann stattdessen die
verifizierten Bytes jeder Datei in Dateireihenfolge, ein Tensor nach dem anderen, an das streamen,
was sie auf das Gerät hochlädt. Nichts wird extrahiert, die Platte wird nicht doppelt belegt, und
der Kaltstart wartet nicht auf einen Entpackschritt.

Das Repository liefert ein vLLM-Plugin mit, das genau das tut:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Die Schritt-für-Schritt-Anleitung, das Rust-Rezept für andere Engines und eine
Fehlerbehebungstabelle finden Sie in [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## Funktionsweise

1. **Segmentierung.** Eine safetensors-Datei wird in ihren Header, jeden Tensor sowie etwaige
   Füll- oder Schlussbytes zerlegt. Tensoren über 16 MiB werden an Zeilengrenzen in Blöcke
   geschnitten. Eine Datei, die kein safetensors ist, bildet ein einzelnes untypisiertes Segment.
2. **Exakte Deduplizierung.** Jedes Segment wird mit BLAKE3 gehasht. Ein Segment, das bereits im
   Speicher liegt (gleiche Bytes, gleicher Dtype), wird nicht erneut geschrieben, über Dateien und
   Bäume hinweg.
3. **Ebenenaufteilung.** Mehrbyte-Dtypes werden in Byte-Ebenen zerlegt, sodass Felder mit
   niedriger Entropie (BF16- und F32-Exponenten) von verrauschten Mantissenbits getrennt werden.
4. **Entropiecodierung.** Die Ebenen werden mit einem vierspurigen rANS-Coder mit statischer
   Tabelle codiert oder als gespeicherte Bytes belassen. BF16-Matrizen verwenden ein
   Kontextmodell: Die Exponentenebene wird pro Zeilenskalen-Bin codiert, die Vorzeichen- und
   Mantissenebene pro Exponentenwert.
5. **Verifikation.** Blobs tragen eine Prüfsumme, Manifeste tragen eine Prüfsumme, jedes
   dekodierte Segment wird mit seinem aufgezeichneten Hash verglichen, und jede wiederhergestellte
   oder gestreamte Datei wird mit ihrem BLAKE3-Hash der Gesamtdatei verglichen. Details:
   [docs/format.md](../format.md).

<a id="benchmarks"></a>

## Benchmarks

Die Einsparungen hängen vom Inhalt ab. Typische verlustfreie Ergebnisse je Dtype: BF16-Gewichte
sparen etwa 34 %, FP8 (E4M3) etwa 17-18 %, F32-Checkpoints etwa 19 %, gepackte FP4- und
GGUF-quantisierte Dateien etwa 3-5 %, und Tensoren, die sich Checkpoints teilen, werden nur einmal
gespeichert. Eine gemischte Sammlung von mehreren hundert GB, in der viele Modelle Tensoren
teilen, sparte insgesamt etwa 29 %. Methode, Einschränkungen und Befehle zur Reproduktion:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## Sicherheitsmodell

- Quellen werden beim Einlesen schreibgeschützt geöffnet.
- Jeder Schreibvorgang in den Speicher oder in ein Ziel läuft über eine temporäre Datei, die mit
  fsync gesichert und an Ort und Stelle umbenannt wird; bei einem Fehler bleibt nichts zurück.
- Die Extraktion weigert sich, in ein nicht leeres Ziel zu schreiben.
- Freigeben und Neupacken verweigern die Ausführung, wenn sie nicht belegen können, dass der
  Speicher die betreffenden Bytes enthält, und nennen die Datei, die sie gestoppt hat.
- Baumpfade und Symlink-Ziele werden validiert; Links müssen relativ sein und innerhalb des Baums
  bleiben, und Gerätedateien, Sockets und FIFOs werden abgelehnt.
- Streams sind nur gültig, wenn der Aufruf Erfolg meldet. Ein Verbraucher muss alles verwerfen,
  was er empfangen hat, wenn der Stream einen Fehler meldet.
- Es gibt keinen Netzwerkzugriff und keinen automatischen Download von irgendetwas.

<a id="documentation"></a>

## Dokumentation

| Dokument | Inhalt |
|---|---|
| [docs/format.md](../format.md) | Speicherlayout, Manifeste, Baumeinträge, Versionierung |
| [docs/cli.md](../cli.md) | `cowctl`-Referenz |
| [docs/library.md](../library.md) | Rust-API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | Aufbau von Direkt-auf-die-GPU-Starts |
| [docs/benchmarks.md](../benchmarks.md) | Ergebnisse und Reproduktion |
| [docs/languages.md](../languages.md) | Übersetzungen |

<a id="contributing"></a>

## Mitwirken

Issues und Pull Requests sind willkommen. Halten Sie Änderungen klein und fokussiert, fügen Sie
Tests hinzu, die ausschließlich synthetische Daten verwenden, und stellen Sie sicher, dass
`cargo fmt`, `cargo clippy` und die Testsuite durchlaufen. Binden Sie keine echten Modellgewichte
oder privaten Daten in Tests, Issues oder Pull Requests ein.

<a id="license"></a>

## Lizenz

Doppelt lizenziert unter AGPL-3.0-only oder einer kommerziellen Lizenz (siehe
[LICENSE](../../LICENSE) und [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Kommerzielle Lizenzen werden über
Chiron Courseworks (https://chironcourseworks.com) vergeben.
