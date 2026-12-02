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

*Compressed Open Weights: ukládejte váhy modelů bezeztrátově, obnovujte přesné bajty nebo je streamujte přímo do GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Rychlý start](#quick-start)** • **[Instalace](#install)** • **[CLI](#command-line)** • **[Knihovna](#library)** • **[Přímo do GPU](#direct-to-gpu)** • **[Benchmarky](#benchmarks)** • **[Přispívání](#contributing)** • **[Licence](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • **Čeština** • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Všechny jazyky](../languages.md)

</div>

<a id="introduction"></a>

## Úvod

Soubory s vahami modelů jsou velké a počítač, který uchovává několik checkpointů, fine-tunovaných
modelů a kvantizovaných variant, vynakládá většinu disku na bajty, které se opakují nebo nesou
málo informací. COW (Compressed Open Weights) je knihovna v Rustu a nástroj příkazového řádku,
`cowctl`, který tyto soubory ukládá do kompaktního úložiště adresovaného obsahem a vrací je
**bajt po bajtu**.

- **Bezeztrátově.** Každý soubor obnovený z úložiště je shodný se souborem, který do něj vstoupil.
  Hash BLAKE3 celého souboru se zaznamená při načtení a ověřuje se při každé obnově i každém
  streamu.
- **Pouze lokálně.** Úložiště je adresář obyčejných souborů. COW neotevírá žádná síťová spojení a
  nic nestahuje.
- **Při selhání uzavřeno (fail closed).** Chybějící blob, poškozený segment, špatný kontrolní
  součet nebo neshoda hashe je chyba, nikdy tichá náhrada. Obnova zapisuje do dočasného souboru
  nebo adresáře a na cílové místo ho přejmenuje až po ověření.
- **Extrahovaná kopie není potřeba.** Stejné ověřené bajty lze streamovat spotřebiteli
  (`cowctl tree-cat` nebo streamovací API v Rustu), takže inferenční engine může načítat váhy
  přímo do paměti GPU, aniž by nejprve zapisoval rozbalenou kopii na disk.

<a id="highlights"></a>

## Hlavní vlastnosti

- Přesná deduplikace shodných tenzorů napříč soubory, checkpointy a modely.
- Rozdělení na bajtové roviny a entropické kódování (rANS) s ohledem na dtype pro BF16, F16, F32 a
  další vícebajtové dtypy; kódování s kontextovým modelem pro matice BF16.
- Funguje s libovolným souborem: soubory safetensors se dělí po tenzorech, vše ostatní (GGUF,
  JSON, tokenizery, text) se ukládá jako jediný segment.
- Celé adresářové stromy včetně symbolických odkazů a oprávnění, například rozložení cache
  Hugging Face.
- Paralelní načítání a obnova s nastavitelným rozpočtem paměti.
- Pracovní postup extrakce, úprav, opětovného zabalení a uvolnění pro pracovní kopie.
- Streamovací API, které ověří každý segment dříve, než jsou jeho bajty vyslány.
- Plugin formátu načítání pro vLLM (`--load-format cow`) postavený na streamovací cestě.

<a id="quick-start"></a>

## Rychlý start

```bash
# 1. Sestavení
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Načtení adresářového stromu (složka s modely, cache Hugging Face, cokoli)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Kontrola toho, co je uloženo
cowctl "$STORE" tree-ls my-models

# 4. Streamování jednoho uloženého souboru a porovnání s originálem
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Extrakce celého stromu (každý soubor se před přejmenováním na cílové místo ověří)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Načítání zdroj pouze čte; nikdy ho nemění ani neodstraňuje. Originály smažte sami, až budete s
úložištěm spokojeni, nebo použijte `tree-release` na extrahované kopii, abyste ji po ověření
vůči úložišti znovu odstranili.

<a id="install"></a>

## Instalace

Vyžaduje stabilní toolchain Rustu.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Chcete-li používat COW z jiného projektu v Rustu, přidejte závislost na crate `cow` v
`crates/cow`.

Plugin pro vLLM je čistý Python:

```bash
pip install ./python
```

Instalaci pluginu bez pipu najdete v [Přímo do GPU](../direct-to-gpu.md).

<a id="command-line"></a>

## Příkazový řádek

`cowctl <store-dir> <command> <args...>`

| Příkaz | Účel |
|---|---|
| `tree-ingest <name> <dir>` | uloží adresářový strom |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | znovu sestaví strom, volitelně částečně |
| `tree-cat <name> <relpath>` | streamuje jeden uložený soubor na stdout |
| `tree-ls <name>` | vypíše soubory a symbolické odkazy |
| `tree-has <name>` | skončí s 0, když je strom uložen, jinak s 4 |
| `tree-status <dest>` | stav clean / modified / repacked extrahovaného stromu |
| `tree-repack <dest>` | uloží úpravy provedené v extrahovaném stromu |
| `tree-release <dest>` | smaže extrahovaný strom, který je bezpečně uložen |
| `file-ingest <name> <path>` | uloží jeden soubor |
| `file-extract <name> <dest-dir>` | obnoví jeden soubor |

Návratové kódy: 0 úspěch, 1 chyba, 3 odmítnuto, 4 neuloženo. Úplná reference:
[docs/cli.md](../cli.md).

<a id="library"></a>

## Knihovna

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

Crate dále nabízí načtení, extrakci, opětovné zabalení a uvolnění jednotlivých souborů, ekvivalenty
pro celé stromy, ověřené streamování (`stream_tree_file`, `stream_safetensors`) a zjišťování pouze
z hlavičky (`safetensors_header`). Viz [docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## Přímo do GPU

Inferenční engine obvykle čte soubory vah z disku, což znamená, že komprimované úložiště je nutné
nejprve rozbalit do druhé úplné kopie. COW může místo toho streamovat ověřené bajty každého
souboru v pořadí souboru, po jednom tenzoru, tomu, co je nahrává na zařízení. Nic se neextrahuje,
disk se nepoužívá dvakrát a studený start nečeká na krok rozbalení.

Repozitář obsahuje plugin pro vLLM, který to dělá:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Postup krok za krokem, recept v Rustu pro jiné enginy a tabulka řešení potíží jsou v
[docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## Jak to funguje

1. **Segmentace.** Soubor safetensors se rozdělí na hlavičku, jednotlivé tenzory a případné
   zarovnávací nebo koncové bajty. Tenzory větší než 16 MiB se řežou na bloky na hranicích řádků.
   Soubor, který není safetensors, je jeden netypovaný segment.
2. **Přesná deduplikace.** Každý segment se zahashuje pomocí BLAKE3. Segment, který už je v
   úložišti (stejné bajty, stejný dtype), se znovu nezapisuje, napříč soubory i stromy.
3. **Rozdělení na roviny.** Vícebajtové dtypy se rozdělí na bajtové roviny, aby pole s nízkou
   entropií (exponenty BF16 a F32) byla oddělena od zašuměných bitů mantisy.
4. **Entropické kódování.** Roviny se kódují čtyřproudým kodérem rANS se statickou tabulkou nebo
   se ponechají jako uložené bajty. Matice BF16 používají kontextový model: rovina exponentu se
   kóduje podle koše škály řádku a rovina znaménka a mantisy podle hodnoty exponentu.
5. **Ověření.** Bloby nesou kontrolní součet, manifesty nesou kontrolní součet, každý
   dekódovaný segment se porovnává se zaznamenaným hashem a každý obnovený nebo streamovaný
   soubor se porovnává se svým hashem BLAKE3 celého souboru. Podrobnosti:
   [docs/format.md](../format.md).

<a id="benchmarks"></a>

## Benchmarky

Úspora závisí na obsahu. Typické bezeztrátové výsledky podle dtype: váhy BF16 ušetří přibližně
34 %, FP8 (E4M3) přibližně 17-18 %, checkpointy F32 přibližně 19 %, zabalené soubory FP4 a
kvantizované soubory GGUF přibližně 3-5 % a tenzory sdílené mezi checkpointy se ukládají jen
jednou. Smíšená sbírka o několika stech GB, v níž mnoho modelů sdílí tenzory, ušetřila celkem
přibližně 29 %. Metoda, výhrady a příkazy pro reprodukci:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## Bezpečnostní model

- Zdroje se při načítání otevírají pouze pro čtení.
- Každý zápis do úložiště nebo do cíle probíhá přes dočasný soubor, který se synchronizuje pomocí
  fsync a přejmenuje na cílové místo; při selhání nezůstane nic.
- Extrakce odmítne zapisovat do neprázdného cíle.
- Uvolnění a opětovné zabalení odmítnou jednat, když nedokážou prokázat, že úložiště obsahuje
  dotčené bajty, a uvedou, který soubor je zastavil.
- Cesty ve stromu a cíle symbolických odkazů se validují; odkazy musí být relativní a zůstat
  uvnitř stromu, a uzly zařízení, sockety a fifo se odmítají.
- Streamy jsou platné jen tehdy, když volání vrátí úspěch. Spotřebitel musí zahodit vše, co
  přijal, když stream ohlásí chybu.
- Neexistuje žádný síťový přístup ani automatické stahování čehokoli.

<a id="documentation"></a>

## Dokumentace

| Dokument | Obsah |
|---|---|
| [docs/format.md](../format.md) | rozložení úložiště, manifesty, záznamy stromů, verzování |
| [docs/cli.md](../cli.md) | reference `cowctl` |
| [docs/library.md](../library.md) | Rust API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | sestavení spuštění přímo do GPU |
| [docs/benchmarks.md](../benchmarks.md) | výsledky a reprodukce |
| [docs/languages.md](../languages.md) | překlady |

<a id="contributing"></a>

## Přispívání

Issues a pull requesty jsou vítány. Udržujte změny malé a zaměřené, přidávejte testy, které
používají pouze syntetická data, a ujistěte se, že `cargo fmt`, `cargo clippy` a sada testů
projdou. Do testů, issues ani pull requestů nezahrnujte skutečné váhy modelů ani soukromá data.

<a id="license"></a>

## Licence

Dvojí licence: AGPL-3.0-only nebo komerční licence (viz
[LICENSE](../../LICENSE) a [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Komerční licence vydává
Chiron Courseworks (https://chironcourseworks.com).
