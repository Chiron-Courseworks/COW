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

*Compressed Open Weights: lagra modellvikter förlustfritt, återställ exakt samma byte eller strömma dem direkt till GPU:n.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Snabbstart](#quick-start)** • **[Installation](#install)** • **[CLI](#command-line)** • **[Bibliotek](#library)** • **[Direkt till GPU](#direct-to-gpu)** • **[Prestandatester](#benchmarks)** • **[Bidra](#contributing)** • **[Licens](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • **Svenska** • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Alla språk](../languages.md)

</div>

<a id="introduction"></a>
## Introduktion

Viktfiler för modeller är stora, och en maskin som lagrar flera checkpoints, finjusterade
(fine-tuned) och kvantiserade varianter lägger det mesta av sin disk på byte som upprepas
eller bär lite information. COW (Compressed Open Weights) är ett Rust-bibliotek och ett
kommandoradsverktyg, `cowctl`, som lagrar dessa filer i ett kompakt innehållsadresserat lager
och ger tillbaka dem **byte för byte**.

- **Förlustfritt.** Varje fil som återställs från lagret är identisk med filen som lades in.
  BLAKE3-hashen för hela filen registreras vid inläsning och kontrolleras vid varje
  återställning och varje ström.
- **Enbart lokalt.** Ett lager är en katalog med vanliga filer. COW öppnar inga
  nätverksanslutningar och laddar inte ned något.
- **Felsäkert stängt (fail closed).** En saknad blob, ett skadat segment, en felaktig
  kontrollsumma eller en hash som inte stämmer är ett fel, aldrig en tyst ersättning. En
  återställning skriver till en temporär fil eller katalog och döper om den till sin plats
  först efter verifiering.
- **Ingen utpackad kopia krävs.** Samma verifierade byte kan strömmas till en konsument
  (`cowctl tree-cat` eller Rusts strömnings-API) så att en inferensmotor kan läsa in vikter
  direkt i GPU-minnet utan att först skriva en uppackad kopia till disk.

<a id="highlights"></a>
## Höjdpunkter

- Exakt deduplicering av identiska tensorer över filer, checkpoints och modeller.
- Dtype-medveten uppdelning i byteplan och entropikodning (rANS) för BF16, F16, F32 och andra
  flerbytes-dtype; kontextmodellerad kodning för BF16-matriser.
- Fungerar med alla filer: safetensors-filer delas upp per tensor, allt annat (GGUF, JSON,
  tokenizers, text) lagras som ett enda segment.
- Hela katalogträd, inklusive symboliska länkar och behörigheter, till exempel en
  Hugging Face-cache.
- Parallell inläsning och återställning med konfigurerbar minnesbudget.
- Arbetsflöde för utpackning, redigering, ompackning och frigörande av arbetskopior.
- Strömnings-API som verifierar varje segment innan dess byte skickas ut.
- Ett vLLM-plugin för inläsningsformat (`--load-format cow`) byggt på strömningsvägen.

<a id="quick-start"></a>
## Snabbstart

```bash
# 1. Bygg
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Läs in ett katalogträd (en modellmapp, en Hugging Face-cache, vad som helst)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Granska vad som är lagrat
cowctl "$STORE" tree-ls my-models

# 4. Strömma en lagrad fil och jämför den med originalet
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Packa ut hela trädet (varje fil verifieras innan den döps om till sin plats)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Inläsningen läser bara källan; den ändrar eller tar aldrig bort den. Radera originalen själv
när du är nöjd med lagret, eller använd `tree-release` på en utpackad kopia för att ta bort
den igen efter att den har kontrollerats mot lagret.

<a id="install"></a>
## Installation

Kräver en stabil Rust-verktygskedja.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Om du vill använda COW från ett annat Rust-projekt, lägg till ett beroende på craten `cow` i
`crates/cow`.

vLLM-pluginet är ren Python:

```bash
pip install ./python
```

Se [Direkt till GPU](../direct-to-gpu.md) för att installera pluginet utan pip.

<a id="command-line"></a>
## Kommandorad

`cowctl <store-dir> <command> <args...>`

| Kommando | Syfte |
|---|---|
| `tree-ingest <name> <dir>` | lagra ett katalogträd |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | bygg upp ett träd, eventuellt delvis |
| `tree-cat <name> <relpath>` | strömma en lagrad fil till stdout |
| `tree-ls <name>` | lista filer och symboliska länkar |
| `tree-has <name>` | avslutar med 0 när trädet är lagrat, annars 4 |
| `tree-status <dest>` | tillstånd för ett utpackat träd: clean / modified / repacked |
| `tree-repack <dest>` | lagra ändringar som gjorts i ett utpackat träd |
| `tree-release <dest>` | radera ett utpackat träd som är säkert lagrat |
| `file-ingest <name> <path>` | lagra en fil |
| `file-extract <name> <dest-dir>` | återställ en fil |

Slutkoder: 0 lyckades, 1 fel, 3 vägrad, 4 inte lagrad. Fullständig referens:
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

Craten erbjuder även inläsning, utpackning, ompackning och frigörande av enskilda filer,
motsvarigheter för hela träd, verifierad strömning (`stream_tree_file`,
`stream_safetensors`) och upptäckt enbart från huvudet (`safetensors_header`). Se
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Direkt till GPU

En inferensmotor läser normalt viktfiler från disk, vilket innebär att det komprimerade
lagret först måste packas upp till en andra fullständig kopia. COW kan i stället strömma de
verifierade byten i varje fil i filordning, en tensor i taget, till det som laddar upp dem
till enheten. Inget packas ut, disken används inte två gånger och kallstarten väntar inte på
något uppackningssteg.

Repositoryt innehåller ett vLLM-plugin som gör detta:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Steg-för-steg-receptet, Rust-receptet för andra motorer och en felsökningstabell finns i
[docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Så fungerar det

1. **Segmentering.** En safetensors-fil delas upp i sitt huvud, varje tensor och eventuella
   utfyllnads- eller avslutande byte. Tensorer större än 16 MiB skärs i bitar på radgränser.
   En fil som inte är safetensors är ett enda otypat segment.
2. **Exakt deduplicering.** Varje segment hashas med BLAKE3. Ett segment som redan finns i
   lagret (samma byte, samma dtype) skrivs inte igen, varken över filer eller över träd.
3. **Uppdelning i plan.** Flerbytes-dtype delas upp i byteplan så att fält med låg entropi
   (BF16- och F32-exponenter) skiljs från brusiga mantissbitar.
4. **Entropikodning.** Planen kodas med en fyrfilig rANS-kodare med statisk tabell eller
   behålls som lagrade byte. BF16-matriser använder en kontextmodell: exponentplanet kodas
   per radskalningsbin och tecken- och mantissplanet per exponentvärde.
5. **Verifiering.** Blobbar har en kontrollsumma, manifest har en kontrollsumma, varje
   avkodat segment jämförs med sin registrerade hash och varje återställd eller strömmad fil
   jämförs med sin BLAKE3-hash för hela filen. Detaljer: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Prestandatester

Besparingen beror på innehållet. Typiska förlustfria resultat per dtype: BF16-vikter sparar
cirka 34 %, FP8 (E4M3) cirka 17-18 %, F32-checkpoints cirka 19 %, packade FP4-filer och
GGUF-kvantiserade filer cirka 3-5 %, och tensorer som delas mellan checkpoints lagras en
gång. En blandad samling på flera hundra GB där många modeller delar tensorer sparade
cirka 29 % totalt. Metod, förbehåll och kommandon för att återskapa resultaten:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Säkerhetsmodell

- Källor öppnas skrivskyddat under inläsning.
- Varje skrivning till lagret eller till en destination går via en temporär fil som fsyncas
  och döps om till sin plats; vid fel lämnas inget kvar.
- Utpackning vägrar skriva till en destination som inte är tom.
- Frigörande och ompackning vägrar agera när de inte kan bevisa att lagret innehåller de
  berörda byten, och anger vilken fil som stoppade dem.
- Trädsökvägar och mål för symboliska länkar valideras; länkar måste vara relativa och
  stanna inom trädet, och enhetsnoder, sockets och fifos avvisas.
- Strömmar är giltiga endast om anropet returnerar framgång. En konsument måste kassera allt
  den tagit emot när strömmen rapporterar ett fel.
- Det finns ingen nätverksåtkomst och ingen automatisk nedladdning av något.

<a id="documentation"></a>
## Dokumentation

| Dokument | Innehåll |
|---|---|
| [docs/format.md](../format.md) | lagrets layout, manifest, trädposter, versionshantering |
| [docs/cli.md](../cli.md) | referens för `cowctl` |
| [docs/library.md](../library.md) | Rust-API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | att bygga starter direkt till GPU |
| [docs/benchmarks.md](../benchmarks.md) | resultat och återskapande |
| [docs/languages.md](../languages.md) | översättningar |

<a id="contributing"></a>
## Bidra

Issues och pull requests är välkomna. Håll ändringarna små och fokuserade, lägg till tester
som enbart använder syntetiska data och se till att `cargo fmt`, `cargo clippy` och
testsviten går igenom. Ta inte med verkliga modellvikter eller privata data i tester, issues
eller pull requests.

<a id="license"></a>
## Licens

Dubbellicensierad under AGPL-3.0-only eller en kommersiell licens (se
[LICENSE](../../LICENSE) och [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Kommersiella licenser utfärdas via
Chiron Courseworks (https://chironcourseworks.com).
