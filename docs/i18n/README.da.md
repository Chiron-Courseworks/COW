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

*Compressed Open Weights: gem modelvægte tabsfrit, gendan de nøjagtige bytes, eller stream dem direkte til GPU'en.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Kom godt i gang](#quick-start)** • **[Installation](#install)** • **[CLI](#command-line)** • **[Bibliotek](#library)** • **[Direkte til GPU](#direct-to-gpu)** • **[Benchmarks](#benchmarks)** • **[Bidrag](#contributing)** • **[Licens](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • **Dansk** • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Alle sprog](../languages.md)

</div>

<a id="introduction"></a>
## Introduktion

Filer med modelvægte er store, og en maskine, der gemmer flere checkpoints, finjusteringer
og kvantiserede varianter, bruger det meste af sin disk på bytes, der gentages, eller som
bærer ringe information. COW (Compressed Open Weights) er et Rust-bibliotek og et
kommandolinjeværktøj, `cowctl`, der gemmer disse filer i et kompakt indholdsadresseret
lager og giver dem tilbage **byte for byte**.

- **Tabsfri.** Hver fil, der gendannes fra lageret, er identisk med den fil, der gik
  ind. BLAKE3-hashen for hele filen registreres ved indlæsning og kontrolleres ved hver
  gendannelse og hver stream.
- **Kun lokalt.** Et lager er en mappe med almindelige filer. COW åbner ingen
  netværksforbindelser og henter ingenting.
- **Fejler lukket.** En manglende blob, et beskadiget segment, en forkert kontrolsum eller et
  hash-misforhold er en fejl, aldrig en stiltiende erstatning. En gendannelse skriver til en
  midlertidig fil eller mappe og omdøber den på plads først efter verifikation.
- **Ingen udpakket kopi nødvendig.** De samme verificerede bytes kan streames til en
  forbruger (`cowctl tree-cat` eller Rusts streaming-API), så en inferensmotor kan
  indlæse vægte direkte i GPU-hukommelsen uden først at skrive en dekomprimeret kopi til disken.

<a id="highlights"></a>
## Hovedpunkter

- Eksakt deduplikering af identiske tensorer på tværs af filer, checkpoints og modeller.
- Dtype-bevidst opdeling i byte-planer og entropikodning (rANS) for BF16, F16, F32 og
  andre dtypes med flere bytes; kontekstmodelleret kodning for BF16-matricer.
- Virker på enhver fil: safetensors-filer opdeles pr. tensor, alt andet (GGUF,
  JSON, tokenizere, tekst) gemmes som ét enkelt segment.
- Hele katalogtræer, inklusive symlinks og tilladelser, f.eks. en Hugging Face-
  cache-struktur.
- Parallel indlæsning og gendannelse med et konfigurerbart hukommelsesbudget.
- Arbejdsgang til at udpakke, redigere, genpakke og frigive arbejdskopier.
- Streaming-API, der verificerer hvert segment, før dets bytes udsendes.
- Et vLLM-plugin til indlæsningsformat (`--load-format cow`) bygget på streaming-stien.

<a id="quick-start"></a>
## Kom godt i gang

```bash
# 1. Byg
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Indlæs et katalogtræ (en modelmappe, en Hugging Face-cache, hvad som helst)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Se, hvad der er gemt
cowctl "$STORE" tree-ls my-models

# 4. Stream én gemt fil, og sammenlign den med originalen
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Udpak hele træet (hver fil verificeres, før den omdøbes på plads)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Indlæsning læser kun kilden; den ændrer eller fjerner den aldrig. Slet selv originalerne,
når du er tilfreds med lageret, eller brug `tree-release` på en udpakket kopi for at
fjerne den igen, efter at den er kontrolleret mod lageret.

<a id="install"></a>
## Installation

Kræver en stabil Rust-toolchain.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Hvis du vil bruge COW fra et andet Rust-projekt, skal du afhænge af crate'en `cow` i `crates/cow`.

vLLM-pluginet er almindelig Python:

```bash
pip install ./python
```

Se [Direkte til GPU](../direct-to-gpu.md) for at installere pluginet uden pip.

<a id="command-line"></a>
## Kommandolinje

`cowctl <store-dir> <command> <args...>`

| Kommando | Formål |
|---|---|
| `tree-ingest <name> <dir>` | gem et katalogtræ |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | genopbyg et træ, evt. delvist |
| `tree-cat <name> <relpath>` | stream én gemt fil til stdout |
| `tree-ls <name>` | vis filer og symlinks |
| `tree-has <name>` | afslut med 0, når træet er gemt, ellers 4 |
| `tree-status <dest>` | tilstanden clean / modified / repacked for et udpakket træ |
| `tree-repack <dest>` | gem ændringer foretaget i et udpakket træ |
| `tree-release <dest>` | slet et udpakket træ, der er sikkert gemt |
| `file-ingest <name> <path>` | gem én fil |
| `file-extract <name> <dest-dir>` | gendan én fil |

Afslutningskoder: 0 succes, 1 fejl, 3 afvist, 4 ikke gemt. Fuld reference:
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

Crate'en udstiller også indlæsning, udpakning, genpakning og frigivelse af enkeltfiler,
tilsvarende funktioner for hele træer, verificeret streaming (`stream_tree_file`,
`stream_safetensors`) og opdagelse alene ud fra headeren (`safetensors_header`). Se
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Direkte til GPU

En inferensmotor læser normalt vægtfiler fra disken, hvilket betyder, at det komprimerede
lager først skal pakkes ud til en fuld kopi mere. COW kan i stedet streame de
verificerede bytes fra hver fil i filens rækkefølge, én tensor ad gangen, til det, der
uploader dem til enheden. Intet udpakkes, disken bruges ikke to gange, og koldstart
venter ikke på et udpakningstrin.

Repositoriet leveres med et vLLM-plugin, der gør dette:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Trin-for-trin-opskriften, Rust-opskriften til andre motorer og en tabel til fejlfinding
findes i [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Sådan fungerer det

1. **Segmentering.** En safetensors-fil opdeles i sin header, hver tensor og eventuel
   udfyldning eller afsluttende bytes. Tensorer større end 16 MiB skæres i bidder på
   rækkegrænser. En fil, der ikke er safetensors, er ét utypet segment.
2. **Eksakt dedup.** Hvert segment hashes med BLAKE3. Et segment, der allerede findes i
   lageret (samme bytes, samme dtype), skrives ikke igen, på tværs af filer og træer.
3. **Planopdeling.** Dtypes med flere bytes opdeles i byte-planer, så felter med
   lav entropi (BF16- og F32-eksponenter) adskilles fra støjende mantissebits.
4. **Entropikodning.** Planer kodes med en rANS-koder med fire baner og statiske tabeller
   eller gemmes som rå bytes. BF16-matricer bruger en kontekstmodel: eksponentplanet
   kodes pr. rækkeskala-bin, og tegn- og mantisseplanet pr. eksponentværdi.
5. **Verifikation.** Blobs har en kontrolsum, manifester har en kontrolsum, hvert dekodet
   segment sammenlignes med sin registrerede hash, og hver gendannet eller streamet fil
   sammenlignes med sin BLAKE3-hash for hele filen. Detaljer: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Benchmarks

Besparelserne afhænger af indholdet. Typiske tabsfrie resultater pr. dtype: BF16-vægte sparer
omkring 34 %, FP8 (E4M3) omkring 17-18 %, F32-checkpoints omkring 19 %, pakket FP4 og
GGUF-kvantiserede filer omkring 3-5 %, og tensorer, der deles mellem checkpoints, gemmes
én gang. En blandet samling på flere hundrede GB, hvor mange modeller deler tensorer, sparede
omkring 29 % samlet set. Metode, forbehold og kommandoer til reproduktion:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Sikkerhedsmodel

- Kilder åbnes skrivebeskyttet under indlæsning.
- Hver skrivning til lageret eller til en destination går gennem en midlertidig fil, der
  fsynces og omdøbes på plads; ved fejl efterlades intet.
- Udpakning nægter at skrive i en ikke-tom destination.
- Frigivelse og genpakning nægter at handle, når de ikke kan bevise, at lageret rummer de
  pågældende bytes, og angiver, hvilken fil der stoppede dem.
- Træstier og symlink-mål valideres; links skal være relative og blive inden for
  træet, og enhedsnoder, sockets og fifoer afvises.
- Streams er kun gyldige, hvis kaldet returnerer succes. En forbruger skal kassere alt,
  hvad den har modtaget, når streamen rapporterer en fejl.
- Der er ingen netværksadgang og ingen automatisk download af noget som helst.

<a id="documentation"></a>
## Dokumentation

| Dokument | Indhold |
|---|---|
| [docs/format.md](../format.md) | lagerstruktur, manifester, træposter, versionering |
| [docs/cli.md](../cli.md) | `cowctl`-reference |
| [docs/library.md](../library.md) | Rust-API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | opbygning af direkte-til-GPU-opstarter |
| [docs/benchmarks.md](../benchmarks.md) | resultater og reproduktion |
| [docs/languages.md](../languages.md) | oversættelser |

<a id="contributing"></a>
## Bidrag

Issues og pull requests er velkomne. Hold ændringer små og fokuserede, tilføj tests, der
kun bruger syntetiske data, og sørg for, at `cargo fmt`, `cargo clippy` og testsuiten består.
Medtag ikke rigtige modelvægte eller private data i tests, issues eller pull requests.

<a id="license"></a>
## Licens

Dobbeltlicenseret under AGPL-3.0-only eller en kommerciel licens (se
[LICENSE](../../LICENSE) og [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Kommercielle licenser udstedes gennem
Chiron Courseworks (https://chironcourseworks.com).
