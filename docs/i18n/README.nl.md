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

*Compressed Open Weights: sla modelgewichten verliesvrij op, herstel de exacte bytes of stream ze rechtstreeks naar de GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Snel aan de slag](#quick-start)** • **[Installatie](#install)** • **[CLI](#command-line)** • **[Bibliotheek](#library)** • **[Rechtstreeks naar de GPU](#direct-to-gpu)** • **[Benchmarks](#benchmarks)** • **[Bijdragen](#contributing)** • **[Licentie](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • **Nederlands** • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Alle talen](../languages.md)

</div>

<a id="introduction"></a>

## Inleiding

Bestanden met modelgewichten zijn groot, en een machine die meerdere checkpoints, fine-tunes en
gekwantiseerde varianten bewaart, besteedt het grootste deel van haar schijf aan bytes die zich
herhalen of weinig informatie bevatten. COW (Compressed Open Weights) is een Rust-bibliotheek en
een opdrachtregelprogramma, `cowctl`, dat die bestanden opslaat in een compacte, op inhoud
geadresseerde opslag en ze **byte voor byte** teruggeeft.

- **Verliesvrij.** Elk bestand dat uit de opslag wordt hersteld, is identiek aan het bestand dat
  erin ging. De BLAKE3-hash van het volledige bestand wordt bij het inlezen vastgelegd en bij elk
  herstel en elke stream gecontroleerd.
- **Alleen lokaal.** Een opslag is een map met gewone bestanden. COW opent geen netwerkverbindingen
  en downloadt niets.
- **Fail closed.** Een ontbrekende blob, een beschadigd segment, een foute controlesom of een
  hash-afwijking is een fout, nooit een stille vervanging. Een herstel schrijft naar een tijdelijk
  bestand of een tijdelijke map en hernoemt die pas na verificatie naar de definitieve plek.
- **Geen uitgepakte kopie nodig.** Dezelfde geverifieerde bytes kunnen naar een afnemer worden
  gestreamd (`cowctl tree-cat`, of de Rust-streaming-API), zodat een inferentie-engine gewichten
  rechtstreeks in het GPU-geheugen kan laden zonder eerst een uitgepakte kopie naar schijf te
  schrijven.

<a id="highlights"></a>

## Kenmerken

- Exacte deduplicatie van identieke tensoren over bestanden, checkpoints en modellen heen.
- Dtype-bewuste opsplitsing in byte-vlakken en entropiecodering (rANS) voor BF16, F16, F32 en
  andere multi-byte-dtypes; contextgemodelleerde codering voor BF16-matrices.
- Werkt met elk bestand: safetensors-bestanden worden per tensor opgesplitst, al het andere
  (GGUF, JSON, tokenizers, tekst) wordt als één segment opgeslagen.
- Volledige mappenbomen, inclusief symlinks en rechten, zoals de indeling van een
  Hugging Face-cache.
- Parallel inlezen en herstellen met een configureerbaar geheugenbudget.
- Workflow voor uitpakken, bewerken, opnieuw verpakken en vrijgeven van werkkopieën.
- Streaming-API die elk segment verifieert voordat de bytes worden uitgezonden.
- Een vLLM-laadformaat-plugin (`--load-format cow`) gebouwd op het streamingpad.

<a id="quick-start"></a>

## Snel aan de slag

```bash
# 1. Bouwen
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Een mappenboom inlezen (een modelmap, een Hugging Face-cache, wat dan ook)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Bekijken wat is opgeslagen
cowctl "$STORE" tree-ls my-models

# 4. Eén opgeslagen bestand streamen en vergelijken met het origineel
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. De hele boom uitpakken (elk bestand wordt geverifieerd voordat het op zijn plek wordt hernoemd)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Het inlezen leest alleen de bron; het wijzigt of verwijdert die nooit. Verwijder de originelen
zelf zodra u tevreden bent met de opslag, of gebruik `tree-release` op een uitgepakte kopie om
die weer te verwijderen nadat hij met de opslag is vergeleken.

<a id="install"></a>

## Installatie

Vereist een stabiele Rust-toolchain.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Om COW vanuit een ander Rust-project te gebruiken, hangt u af van de crate `cow` in `crates/cow`.

De vLLM-plugin is gewone Python:

```bash
pip install ./python
```

Zie [Rechtstreeks naar de GPU](../direct-to-gpu.md) voor het installeren van de plugin zonder pip.

<a id="command-line"></a>

## Opdrachtregel

`cowctl <store-dir> <command> <args...>`

| Opdracht | Doel |
|---|---|
| `tree-ingest <name> <dir>` | slaat een mappenboom op |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | herbouwt een boom, eventueel gedeeltelijk |
| `tree-cat <name> <relpath>` | streamt één opgeslagen bestand naar stdout |
| `tree-ls <name>` | toont bestanden en symlinks |
| `tree-has <name>` | eindigt met 0 als de boom is opgeslagen, anders met 4 |
| `tree-status <dest>` | clean / modified / repacked-status van een uitgepakte boom |
| `tree-repack <dest>` | slaat wijzigingen aan een uitgepakte boom op |
| `tree-release <dest>` | verwijdert een uitgepakte boom die veilig is opgeslagen |
| `file-ingest <name> <path>` | slaat één bestand op |
| `file-extract <name> <dest-dir>` | herstelt één bestand |

Exitcodes: 0 geslaagd, 1 fout, 3 geweigerd, 4 niet opgeslagen. Volledige naslag:
[docs/cli.md](../cli.md).

<a id="library"></a>

## Bibliotheek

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

De crate biedt ook inlezen, uitpakken, opnieuw verpakken en vrijgeven van losse bestanden, de
equivalenten voor hele bomen, geverifieerd streamen (`stream_tree_file`, `stream_safetensors`) en
ontdekking op basis van alleen de header (`safetensors_header`). Zie
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## Rechtstreeks naar de GPU

Een inferentie-engine leest gewichtsbestanden normaal van schijf, wat betekent dat de
gecomprimeerde opslag eerst naar een tweede volledige kopie moet worden uitgepakt. COW kan in
plaats daarvan de geverifieerde bytes van elk bestand, in bestandsvolgorde, één tensor tegelijk,
streamen naar wat ze naar het apparaat uploadt. Er wordt niets uitgepakt, de schijf wordt niet
twee keer gebruikt en de koude start wacht niet op een uitpakstap.

De repository bevat een vLLM-plugin die dit doet:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Het stapsgewijze recept, het Rust-recept voor andere engines en een tabel voor probleemoplossing
staan in [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## Hoe het werkt

1. **Segmentatie.** Een safetensors-bestand wordt opgesplitst in de header, elke tensor en eventuele
   opvul- of afsluitende bytes. Tensoren groter dan 16 MiB worden op rijgrenzen in brokken
   gesneden. Een bestand dat geen safetensors is, vormt één ongetypeerd segment.
2. **Exacte deduplicatie.** Elk segment wordt gehasht met BLAKE3. Een segment dat al in de opslag
   staat (dezelfde bytes, hetzelfde dtype) wordt niet opnieuw geschreven, over bestanden en bomen
   heen.
3. **Vlakopsplitsing.** Multi-byte-dtypes worden in byte-vlakken gesplitst, zodat velden met lage
   entropie (BF16- en F32-exponenten) gescheiden worden van ruisige mantissabits.
4. **Entropiecodering.** Vlakken worden gecodeerd met een rANS-codeerder met statische tabel en vier
   banen, of als opgeslagen bytes bewaard. BF16-matrices gebruiken een contextmodel: het
   exponentvlak wordt per rijschaalbin gecodeerd en het teken- en mantissavlak per exponentwaarde.
5. **Verificatie.** Blobs hebben een controlesom, manifesten hebben een controlesom, elk
   gedecodeerd segment wordt vergeleken met zijn vastgelegde hash en elk hersteld of gestreamd
   bestand wordt vergeleken met zijn BLAKE3-hash van het hele bestand. Details:
   [docs/format.md](../format.md).

<a id="benchmarks"></a>

## Benchmarks

De besparing hangt af van de inhoud. Typische verliesvrije resultaten per dtype: BF16-gewichten
besparen ongeveer 34%, FP8 (E4M3) ongeveer 17-18%, F32-checkpoints ongeveer 19%, gepakte FP4- en
GGUF-gekwantiseerde bestanden ongeveer 3-5%, en tensoren die tussen checkpoints gedeeld worden,
worden één keer opgeslagen. Een gemengde verzameling van enkele honderden GB waarin veel modellen
tensoren delen, bespaarde in totaal ongeveer 29%. Methode, kanttekeningen en
reproductieopdrachten: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## Veiligheidsmodel

- Bronnen worden tijdens het inlezen alleen-lezen geopend.
- Elke schrijfactie naar de opslag of naar een bestemming gaat via een tijdelijk bestand dat met
  fsync wordt weggeschreven en op zijn plek wordt hernoemd; bij een fout blijft er niets achter.
- Uitpakken weigert te schrijven naar een niet-lege bestemming.
- Vrijgeven en opnieuw verpakken weigeren te handelen wanneer ze niet kunnen aantonen dat de
  opslag de betreffende bytes bevat, en melden welk bestand hen tegenhield.
- Boompaden en symlinkdoelen worden gevalideerd; links moeten relatief zijn en binnen de boom
  blijven, en apparaatbestanden, sockets en fifo's worden geweigerd.
- Streams zijn alleen geldig als de aanroep succes teruggeeft. Een afnemer moet alles weggooien
  wat hij heeft ontvangen wanneer de stream een fout meldt.
- Er is geen netwerktoegang en niets wordt automatisch gedownload.

<a id="documentation"></a>

## Documentatie

| Document | Inhoud |
|---|---|
| [docs/format.md](../format.md) | opslagindeling, manifesten, boomrecords, versiebeheer |
| [docs/cli.md](../cli.md) | `cowctl`-naslag |
| [docs/library.md](../library.md) | Rust-API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | rechtstreeks-naar-de-GPU-starts bouwen |
| [docs/benchmarks.md](../benchmarks.md) | resultaten en reproductie |
| [docs/languages.md](../languages.md) | vertalingen |

<a id="contributing"></a>

## Bijdragen

Issues en pull requests zijn welkom. Houd wijzigingen klein en gericht, voeg tests toe die alleen
synthetische data gebruiken en zorg dat `cargo fmt`, `cargo clippy` en de testsuite slagen. Neem
geen echte modelgewichten of privégegevens op in tests, issues of pull requests.

<a id="license"></a>

## Licentie

Dubbel gelicentieerd onder AGPL-3.0-only of een commerciële licentie (zie
[LICENSE](../../LICENSE) en [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Commerciële licenties worden verstrekt via
Chiron Courseworks (https://chironcourseworks.com).
