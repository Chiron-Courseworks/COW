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

*Compressed Open Weights: ukladajte váhy modelov bezstratovo, obnovte presné bajty alebo ich streamujte priamo na GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Rýchly štart](#quick-start)** • **[Inštalácia](#install)** • **[CLI](#command-line)** • **[Knižnica](#library)** • **[Priamo na GPU](#direct-to-gpu)** • **[Benchmarky](#benchmarks)** • **[Príspevky](#contributing)** • **[Licencia](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • **Slovenčina** • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Všetky jazyky](../languages.md)

</div>

<a id="introduction"></a>
## Úvod

Súbory s váhami modelov sú veľké a počítač, ktorý uchováva viacero checkpointov,
fine-tunovaných a kvantizovaných variantov, vyčerpá väčšinu disku na bajty, ktoré sa
opakujú alebo nesú len málo informácií. COW (Compressed Open Weights) je knižnica v Ruste
a nástroj príkazového riadka `cowctl`, ktoré ukladajú tieto súbory do kompaktného úložiska
adresovaného obsahom a vracajú ich **bajt po bajte**.

- **Bezstratovo.** Každý súbor obnovený z úložiska je identický so súborom, ktorý do
  úložiska vstúpil. Hash BLAKE3 celého súboru sa zaznamená pri načítaní a overí pri každej
  obnove a každom streame.
- **Iba lokálne.** Úložisko je adresár obyčajných súborov. COW neotvára žiadne sieťové
  spojenia a nič nesťahuje.
- **Zlyhanie do bezpečného stavu (fail closed).** Chýbajúci blob, poškodený segment,
  nesprávny kontrolný súčet alebo nezhoda hashu je chyba, nikdy tichá náhrada. Obnova
  zapisuje do dočasného súboru alebo adresára a až po overení ho premenuje na cieľové miesto.
- **Netreba extrahovanú kópiu.** Tie isté overené bajty možno streamovať konzumentovi
  (`cowctl tree-cat` alebo streamovacie API v Ruste), takže inferenčný engine môže načítať
  váhy priamo do pamäte GPU bez toho, aby sa najprv na disk zapísala rozbalená kópia.

<a id="highlights"></a>
## Hlavné vlastnosti

- Presná deduplikácia identických tenzorov naprieč súbormi, checkpointmi a modelmi.
- Rozdelenie na bajtové roviny podľa dtype a entropické kódovanie (rANS) pre BF16, F16, F32
  a ďalšie viacbajtové dtype; kontextovo modelované kódovanie pre matice BF16.
- Funguje s ľubovoľným súborom: súbory safetensors sa členia po tenzoroch, všetko ostatné
  (GGUF, JSON, tokenizéry, text) sa ukladá ako jediný segment.
- Celé adresárové stromy vrátane symbolických odkazov a oprávnení, napríklad rozloženie
  cache Hugging Face.
- Paralelné načítanie a obnova s nastaviteľným rozpočtom pamäte.
- Pracovný postup extrahovania, úpravy, opätovného zbalenia a uvoľnenia pre pracovné kópie.
- Streamovacie API, ktoré pred vydaním bajtov overí každý segment.
- Plugin formátu načítania pre vLLM (`--load-format cow`) postavený na streamovacej ceste.

<a id="quick-start"></a>
## Rýchly štart

```bash
# 1. Zostavenie
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Načítajte adresárový strom (priečinok modelu, cache Hugging Face, čokoľvek)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Skontrolujte, čo je uložené
cowctl "$STORE" tree-ls my-models

# 4. Streamujte jeden uložený súbor a porovnajte ho s originálom
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Extrahujte celý strom (každý súbor sa pred premenovaním na cieľové miesto overí)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Načítanie zdroj iba číta; nikdy ho nemení ani neodstraňuje. Originály zmažte sami, keď
budete s úložiskom spokojní, alebo použite `tree-release` na extrahovanú kópiu, aby sa po
overení voči úložisku opäť odstránila.

<a id="install"></a>
## Inštalácia

Vyžaduje stabilný toolchain Rustu.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Ak chcete COW používať z iného projektu v Ruste, pridajte závislosť na crate `cow` v
`crates/cow`.

Plugin pre vLLM je čistý Python:

```bash
pip install ./python
```

Inštaláciu pluginu bez pipu nájdete v [Priamo na GPU](../direct-to-gpu.md).

<a id="command-line"></a>
## Príkazový riadok

`cowctl <store-dir> <command> <args...>`

| Príkaz | Účel |
|---|---|
| `tree-ingest <name> <dir>` | uloží adresárový strom |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | zostaví strom, voliteľne len čiastočne |
| `tree-cat <name> <relpath>` | streamuje jeden uložený súbor na stdout |
| `tree-ls <name>` | vypíše súbory a symbolické odkazy |
| `tree-has <name>` | skončí s kódom 0, ak je strom uložený, inak 4 |
| `tree-status <dest>` | stav extrahovaného stromu: clean / modified / repacked |
| `tree-repack <dest>` | uloží úpravy vykonané v extrahovanom strome |
| `tree-release <dest>` | zmaže extrahovaný strom, ktorý je bezpečne uložený |
| `file-ingest <name> <path>` | uloží jeden súbor |
| `file-extract <name> <dest-dir>` | obnoví jeden súbor |

Návratové kódy: 0 úspech, 1 chyba, 3 odmietnuté, 4 neuložené. Úplná referencia:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Knižnica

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

Crate ďalej sprístupňuje načítanie, extrakciu, opätovné zbalenie a uvoľnenie jednotlivých
súborov, ekvivalenty pre celé stromy, overený streaming (`stream_tree_file`,
`stream_safetensors`) a zisťovanie obsahu len z hlavičky (`safetensors_header`). Pozrite
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Priamo na GPU

Inferenčný engine zvyčajne číta súbory s váhami z disku, čo znamená, že komprimované
úložisko treba najprv rozbaliť do druhej úplnej kópie. COW namiesto toho dokáže streamovať
overené bajty každého súboru v poradí v súbore, po jednom tenzore, do čohokoľvek, čo ich
nahráva na zariadenie. Nič sa neextrahuje, disk sa nevyužíva dvakrát a studený štart
nečaká na krok rozbaľovania.

Repozitár obsahuje plugin pre vLLM, ktorý to robí:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Postup krok za krokom, recept v Ruste pre ďalšie enginy a tabuľka riešenia problémov sú v
[docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Ako to funguje

1. **Segmentácia.** Súbor safetensors sa rozdelí na hlavičku, jednotlivé tenzory a prípadné
   výplňové alebo koncové bajty. Tenzory väčšie ako 16 MiB sa režú na bloky na hraniciach
   riadkov. Súbor, ktorý nie je safetensors, tvorí jeden netypovaný segment.
2. **Presná deduplikácia.** Každý segment sa hashuje pomocou BLAKE3. Segment, ktorý už je v
   úložisku (rovnaké bajty, rovnaký dtype), sa nezapisuje znova, naprieč súbormi aj stromami.
3. **Delenie na roviny.** Viacbajtové dtype sa rozdelia na bajtové roviny, aby sa polia s
   nízkou entropiou (exponenty BF16 a F32) oddelili od zašumených bitov mantisy.
4. **Entropické kódovanie.** Roviny sa kódujú štvorpruhovým rANS kodérom so statickými
   tabuľkami alebo sa ponechajú ako uložené bajty. Matice BF16 používajú kontextový model:
   rovina exponentu sa kóduje podľa koša mierky riadku a rovina znamienka a mantisy podľa
   hodnoty exponentu.
5. **Overovanie.** Bloby nesú kontrolný súčet, manifesty nesú kontrolný súčet, každý
   dekódovaný segment sa porovná so zaznamenaným hashom a každý obnovený alebo streamovaný
   súbor sa porovná s hashom BLAKE3 celého súboru. Podrobnosti: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Benchmarky

Úspora závisí od obsahu. Typické bezstratové výsledky podľa dtype: váhy BF16 ušetria asi
34 %, FP8 (E4M3) asi 17-18 %, checkpointy F32 asi 19 %, zbalené FP4 a súbory kvantizované
vo formáte GGUF asi 3-5 % a tenzory zdieľané medzi checkpointmi sa uložia len raz. Zmiešaná
kolekcia niekoľkých stoviek GB, v ktorej mnohé modely zdieľajú tenzory, ušetrila celkovo
asi 29 %. Metóda, upozornenia a príkazy na reprodukciu: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Bezpečnostný model

- Zdroje sa pri načítaní otvárajú iba na čítanie.
- Každý zápis do úložiska alebo do cieľa prechádza cez dočasný súbor, ktorý sa fsyncuje a
  premenuje na cieľové miesto; pri zlyhaní nezostane nič.
- Extrakcia odmietne zapisovať do neprázdneho cieľa.
- Uvoľnenie a opätovné zbalenie odmietnu konať, ak nedokážu preukázať, že úložisko obsahuje
  dotknuté bajty, a uvedú, ktorý súbor ich zastavil.
- Cesty v strome a ciele symbolických odkazov sa validujú; odkazy musia byť relatívne a
  ostať vnútri stromu a zariadenia, sockety a fifo sa odmietajú.
- Stream je platný, len ak volanie skončí úspechom. Konzument musí zahodiť všetko, čo
  dostal, keď stream nahlási chybu.
- Neexistuje žiadny sieťový prístup ani automatické sťahovanie čohokoľvek.

<a id="documentation"></a>
## Dokumentácia

| Dokument | Obsah |
|---|---|
| [docs/format.md](../format.md) | rozloženie úložiska, manifesty, záznamy stromov, verzovanie |
| [docs/cli.md](../cli.md) | referencia `cowctl` |
| [docs/library.md](../library.md) | API v Ruste |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | zostavovanie spúšťaní priamo na GPU |
| [docs/benchmarks.md](../benchmarks.md) | výsledky a reprodukcia |
| [docs/languages.md](../languages.md) | preklady |

<a id="contributing"></a>
## Príspevky

Issues a pull requesty sú vítané. Zmeny udržujte malé a cielené, pridávajte testy, ktoré
používajú iba syntetické dáta, a uistite sa, že prejdú `cargo fmt`, `cargo clippy` aj
testovacia sada. Do testov, issues ani pull requestov nezahŕňajte skutočné váhy modelov ani
súkromné dáta.

<a id="license"></a>
## Licencia

Duálna licencia: AGPL-3.0-only alebo komerčná licencia (pozrite
[LICENSE](../../LICENSE) a [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Komerčné licencie vydáva
Chiron Courseworks (https://chironcourseworks.com).
