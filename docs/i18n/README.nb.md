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

*Compressed Open Weights: lagre modellvekter tapsfritt, gjenopprett nøyaktig de samme bytene eller strøm dem rett til GPU-en.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Hurtigstart](#quick-start)** • **[Installasjon](#install)** • **[CLI](#command-line)** • **[Bibliotek](#library)** • **[Direkte til GPU](#direct-to-gpu)** • **[Ytelsestester](#benchmarks)** • **[Bidra](#contributing)** • **[Lisens](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • **Norsk bokmål** • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Alle språk](../languages.md)

</div>

<a id="introduction"></a>
## Introduksjon

Vektfiler for modeller er store, og en maskin som lagrer flere checkpoints, finjusterte
(fine-tuned) og kvantiserte varianter bruker mesteparten av disken på byte som gjentas eller
bærer lite informasjon. COW (Compressed Open Weights) er et Rust-bibliotek og et
kommandolinjeverktøy, `cowctl`, som lagrer disse filene i et kompakt innholdsadressert lager
og gir dem tilbake **byte for byte**.

- **Tapsfritt.** Hver fil som gjenopprettes fra lageret, er identisk med filen som ble lagt
  inn. BLAKE3-hashen for hele filen registreres ved innlesing og kontrolleres ved hver
  gjenoppretting og hver strøm.
- **Kun lokalt.** Et lager er en katalog med vanlige filer. COW åpner ingen
  nettverkstilkoblinger og laster ikke ned noe.
- **Feiler lukket (fail closed).** En manglende blob, et skadet segment, en feil kontrollsum
  eller en hash som ikke stemmer, er en feil, aldri en stille erstatning. En gjenoppretting
  skriver til en midlertidig fil eller katalog og gir den nytt navn først etter verifisering.
- **Ingen utpakket kopi nødvendig.** De samme verifiserte bytene kan strømmes til en
  forbruker (`cowctl tree-cat` eller Rusts strømme-API), slik at en inferensmotor kan laste
  vekter direkte inn i GPU-minnet uten først å skrive en utpakket kopi til disk.

<a id="highlights"></a>
## Høydepunkter

- Eksakt deduplisering av identiske tensorer på tvers av filer, checkpoints og modeller.
- Dtype-bevisst deling i byteplan og entropikoding (rANS) for BF16, F16, F32 og andre
  flerbyte-dtype; kontekstmodellert koding for BF16-matriser.
- Fungerer med alle filer: safetensors-filer deles per tensor, alt annet (GGUF, JSON,
  tokenizere, tekst) lagres som ett enkelt segment.
- Hele katalogtrær, inkludert symbolske lenker og tillatelser, for eksempel en
  Hugging Face-cache.
- Parallell innlesing og gjenoppretting med konfigurerbart minnebudsjett.
- Arbeidsflyt for utpakking, redigering, ompakking og frigjøring av arbeidskopier.
- Strømme-API som verifiserer hvert segment før bytene sendes ut.
- Et vLLM-programtillegg for lastformat (`--load-format cow`) bygget på strømmeveien.

<a id="quick-start"></a>
## Hurtigstart

```bash
# 1. Bygg
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Les inn et katalogtre (en modellmappe, en Hugging Face-cache, hva som helst)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Se hva som er lagret
cowctl "$STORE" tree-ls my-models

# 4. Strøm én lagret fil og sammenlign den med originalen
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Pakk ut hele treet (hver fil verifiseres før den får sitt endelige navn)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Innlesingen leser bare kilden; den endrer eller fjerner den aldri. Slett originalene selv når
du er fornøyd med lageret, eller bruk `tree-release` på en utpakket kopi for å fjerne den
igjen etter at den er kontrollert mot lageret.

<a id="install"></a>
## Installasjon

Krever en stabil Rust-verktøykjede.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

For å bruke COW fra et annet Rust-prosjekt, legg til en avhengighet av craten `cow` i
`crates/cow`.

vLLM-programtillegget er ren Python:

```bash
pip install ./python
```

Se [Direkte til GPU](../direct-to-gpu.md) for å installere programtillegget uten pip.

<a id="command-line"></a>
## Kommandolinje

`cowctl <store-dir> <command> <args...>`

| Kommando | Formål |
|---|---|
| `tree-ingest <name> <dir>` | lagre et katalogtre |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | bygg opp et tre, eventuelt delvis |
| `tree-cat <name> <relpath>` | strøm én lagret fil til stdout |
| `tree-ls <name>` | list filer og symbolske lenker |
| `tree-has <name>` | avslutter med 0 når treet er lagret, ellers 4 |
| `tree-status <dest>` | tilstand for et utpakket tre: clean / modified / repacked |
| `tree-repack <dest>` | lagre endringer gjort i et utpakket tre |
| `tree-release <dest>` | slett et utpakket tre som er trygt lagret |
| `file-ingest <name> <path>` | lagre én fil |
| `file-extract <name> <dest-dir>` | gjenopprett én fil |

Avslutningskoder: 0 vellykket, 1 feil, 3 avvist, 4 ikke lagret. Full referanse:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Bibliotek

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

Craten tilbyr også innlesing, utpakking, ompakking og frigjøring av enkeltfiler, tilsvarende
funksjoner for hele trær, verifisert strømming (`stream_tree_file`, `stream_safetensors`) og
oppdagelse kun fra headeren (`safetensors_header`). Se [docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Direkte til GPU

En inferensmotor leser vanligvis vektfiler fra disk, noe som betyr at det komprimerte lageret
først må pakkes ut til en andre full kopi. COW kan i stedet strømme de verifiserte bytene i
hver fil i filrekkefølge, én tensor om gangen, til det som laster dem opp til enheten.
Ingenting pakkes ut, disken brukes ikke to ganger, og kaldstart venter ikke på et
utpakkingstrinn.

Repositoryet inneholder et vLLM-programtillegg som gjør dette:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Trinn-for-trinn-oppskriften, Rust-oppskriften for andre motorer og en feilsøkingstabell
finnes i [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Slik fungerer det

1. **Segmentering.** En safetensors-fil deles i headeren, hver tensor og eventuelle
   utfyllings- eller avsluttende byte. Tensorer større enn 16 MiB deles i biter på
   radgrenser. En fil som ikke er safetensors, er ett enkelt utypet segment.
2. **Eksakt deduplisering.** Hvert segment hashes med BLAKE3. Et segment som allerede finnes
   i lageret (samme byte, samme dtype), skrives ikke på nytt, verken på tvers av filer eller
   på tvers av trær.
3. **Deling i plan.** Flerbyte-dtype deles i byteplan slik at felt med lav entropi
   (BF16- og F32-eksponenter) skilles fra støyende mantissebiter.
4. **Entropikoding.** Planene kodes med en firefelts rANS-koder med statisk tabell eller
   beholdes som lagrede byte. BF16-matriser bruker en kontekstmodell: eksponentplanet kodes
   per radskaleringsbin, og tegn- og mantisseplanet per eksponentverdi.
5. **Verifisering.** Blobber har en kontrollsum, manifester har en kontrollsum, hvert
   dekodet segment sammenlignes med sin registrerte hash, og hver gjenopprettet eller
   strømmet fil sammenlignes med sin BLAKE3-hash for hele filen. Detaljer:
   [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Ytelsestester

Besparelsen avhenger av innholdet. Typiske tapsfrie resultater per dtype: BF16-vekter sparer
omtrent 34 %, FP8 (E4M3) omtrent 17-18 %, F32-checkpoints omtrent 19 %, pakkede FP4-filer og
GGUF-kvantiserte filer omtrent 3-5 %, og tensorer som deles mellom checkpoints, lagres én
gang. En blandet samling på flere hundre GB der mange modeller deler tensorer, sparte omtrent
29 % totalt. Metode, forbehold og kommandoer for gjenskaping:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Sikkerhetsmodell

- Kilder åpnes skrivebeskyttet under innlesing.
- Hver skriving til lageret eller til en destinasjon går via en midlertidig fil som fsynces og
  gis nytt navn; ved feil blir ingenting liggende igjen.
- Utpakking nekter å skrive til en destinasjon som ikke er tom.
- Frigjøring og ompakking nekter å handle når de ikke kan bevise at lageret inneholder de
  aktuelle bytene, og sier hvilken fil som stoppet dem.
- Trestier og mål for symbolske lenker valideres; lenker må være relative og forbli innenfor
  treet, og enhetsnoder, sockets og fifoer avvises.
- Strømmer er gyldige bare hvis kallet returnerer suksess. En forbruker må forkaste alt den
  har mottatt når strømmen melder en feil.
- Det finnes ingen nettverkstilgang og ingen automatisk nedlasting av noe.

<a id="documentation"></a>
## Dokumentasjon

| Dokument | Innhold |
|---|---|
| [docs/format.md](../format.md) | lagerets oppbygning, manifester, treposter, versjonering |
| [docs/cli.md](../cli.md) | referanse for `cowctl` |
| [docs/library.md](../library.md) | Rust-API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | bygge oppstarter direkte til GPU |
| [docs/benchmarks.md](../benchmarks.md) | resultater og gjenskaping |
| [docs/languages.md](../languages.md) | oversettelser |

<a id="contributing"></a>
## Bidra

Issues og pull requests er velkomne. Hold endringene små og fokuserte, legg til tester som
bare bruker syntetiske data, og sørg for at `cargo fmt`, `cargo clippy` og testsuiten går
gjennom. Ikke ta med ekte modellvekter eller private data i tester, issues eller pull
requests.

<a id="license"></a>
## Lisens

Dobbeltlisensiert under AGPL-3.0-only eller en kommersiell lisens (se
[LICENSE](../../LICENSE) og [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Kommersielle lisenser utstedes gjennom
Chiron Courseworks (https://chironcourseworks.com).
