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

*Compressed Open Weights: stocați ponderile modelelor fără pierderi, restaurați exact aceiași octeți sau transmiteți-le direct către GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Pornire rapidă](#quick-start)** • **[Instalare](#install)** • **[CLI](#command-line)** • **[Bibliotecă](#library)** • **[Direct pe GPU](#direct-to-gpu)** • **[Benchmark-uri](#benchmarks)** • **[Contribuții](#contributing)** • **[Licență](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • **Română** • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Toate limbile](../languages.md)

</div>

<a id="introduction"></a>
## Introducere

Fișierele cu ponderi de model sunt mari, iar o mașină care păstrează mai multe checkpoint-uri,
variante fine-tuned și variante cuantizate își consumă cea mai mare parte din disc pe octeți
care se repetă sau care poartă puțină informație. COW (Compressed Open Weights) este o
bibliotecă Rust și un instrument de linie de comandă, `cowctl`, care stochează aceste fișiere
într-un depozit compact adresat prin conținut și le restituie **octet cu octet**.

- **Fără pierderi.** Fiecare fișier restaurat din depozit este identic cu fișierul introdus.
  Hash-ul BLAKE3 al întregului fișier este înregistrat la ingestie și verificat la fiecare
  restaurare și la fiecare flux.
- **Doar local.** Un depozit este un director de fișiere simple. COW nu deschide conexiuni de
  rețea și nu descarcă nimic.
- **Eșec închis (fail closed).** Un blob lipsă, un segment corupt, o sumă de control greșită
  sau o nepotrivire de hash este o eroare, niciodată o substituție silențioasă. O restaurare
  scrie într-un fișier sau director temporar și îl redenumește la locul final abia după
  verificare.
- **Nicio copie extrasă necesară.** Aceiași octeți verificați pot fi transmiși în flux unui
  consumator (`cowctl tree-cat` sau API-ul de streaming Rust), astfel încât un motor de
  inferență să poată încărca ponderile direct în memoria GPU fără a scrie mai întâi pe disc o
  copie decomprimată.

<a id="highlights"></a>
## Repere

- Deduplicare exactă a tensorilor identici între fișiere, checkpoint-uri și modele.
- Separare pe planuri de octeți, conștientă de dtype, și codare entropică (rANS) pentru BF16,
  F16, F32 și alte dtype-uri multi-octet; codare cu model contextual pentru matricele BF16.
- Funcționează cu orice fișier: fișierele safetensors sunt împărțite pe tensor, restul
  (GGUF, JSON, tokenizatoare, text) se stochează ca un singur segment.
- Arbori de directoare întregi, inclusiv legături simbolice și permisiuni, de exemplu
  structura unui cache Hugging Face.
- Ingestie și restaurare paralele, cu buget de memorie configurabil.
- Flux de lucru de extragere, editare, reîmpachetare și eliberare pentru copiile de lucru.
- API de streaming care verifică fiecare segment înainte ca octeții săi să fie emiși.
- Un plugin de format de încărcare pentru vLLM (`--load-format cow`) construit pe calea de
  streaming.

<a id="quick-start"></a>
## Pornire rapidă

```bash
# 1. Compilare
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Ingerați un arbore de directoare (un folder de model, un cache Hugging Face, orice)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Inspectați ce este stocat
cowctl "$STORE" tree-ls my-models

# 4. Transmiteți în flux un fișier stocat și comparați-l cu originalul
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Extrageți întregul arbore (fiecare fișier este verificat înainte de redenumirea la locul final)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Ingestia doar citește sursa; nu o modifică și nu o șterge niciodată. Ștergeți singuri
originalele după ce sunteți mulțumiți de depozit sau folosiți `tree-release` pe o copie
extrasă pentru a o elimina din nou, după ce a fost verificată față de depozit.

<a id="install"></a>
## Instalare

Necesită un toolchain Rust stabil.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Pentru a folosi COW dintr-un alt proiect Rust, adăugați dependența de crate-ul `cow` din
`crates/cow`.

Pluginul vLLM este Python simplu:

```bash
pip install ./python
```

Consultați [Direct pe GPU](../direct-to-gpu.md) pentru instalarea pluginului fără pip.

<a id="command-line"></a>
## Linia de comandă

`cowctl <store-dir> <command> <args...>`

| Comandă | Scop |
|---|---|
| `tree-ingest <name> <dir>` | stochează un arbore de directoare |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | reconstruiește un arbore, opțional parțial |
| `tree-cat <name> <relpath>` | transmite un fișier stocat la stdout |
| `tree-ls <name>` | listează fișierele și legăturile simbolice |
| `tree-has <name>` | ieșire 0 când arborele este stocat, 4 în caz contrar |
| `tree-status <dest>` | starea curat / modificat / reîmpachetat a unui arbore extras |
| `tree-repack <dest>` | stochează modificările făcute într-un arbore extras |
| `tree-release <dest>` | șterge un arbore extras care este stocat în siguranță |
| `file-ingest <name> <path>` | stochează un singur fișier |
| `file-extract <name> <dest-dir>` | restaurează un singur fișier |

Coduri de ieșire: 0 succes, 1 eroare, 3 refuzat, 4 nestocat. Referință completă:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Bibliotecă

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

Crate-ul expune de asemenea ingestia, extragerea, reîmpachetarea și eliberarea pentru un
singur fișier, echivalentele pentru arbori întregi, streaming verificat (`stream_tree_file`,
`stream_safetensors`) și descoperire doar pe antet (`safetensors_header`). Consultați
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Direct pe GPU

Un motor de inferență citește de obicei fișierele de ponderi de pe disc, ceea ce înseamnă că
depozitul comprimat trebuie mai întâi despachetat într-o a doua copie completă. COW poate în
schimb să transmită în flux octeții verificați ai fiecărui fișier, în ordinea din fișier, un
tensor pe rând, către orice componentă care îi încarcă pe dispozitiv. Nimic nu este extras,
discul nu este folosit de două ori, iar pornirea la rece nu așteaptă un pas de despachetare.

Depozitul include un plugin vLLM care face acest lucru:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Rețeta pas cu pas, rețeta Rust pentru alte motoare și un tabel de depanare se găsesc în
[docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Cum funcționează

1. **Segmentare.** Un fișier safetensors este împărțit în antet, fiecare tensor și orice
   octeți de umplutură sau finali. Tensorii mai mari de 16 MiB sunt tăiați în bucăți la
   limitele rândurilor. Un fișier care nu este safetensors este un singur segment netipizat.
2. **Deduplicare exactă.** Fiecare segment este hash-uit cu BLAKE3. Un segment deja prezent în
   depozit (aceiași octeți, același dtype) nu este scris din nou, între fișiere și între
   arbori.
3. **Separare pe planuri.** Dtype-urile multi-octet sunt împărțite în planuri de octeți, astfel
   încât câmpurile cu entropie scăzută (exponenții BF16 și F32) să fie separate de biții
   zgomotoși ai mantisei.
4. **Codare entropică.** Planurile sunt codate cu un codor rANS cu tabel static pe patru benzi
   sau păstrate ca octeți stocați. Matricele BF16 folosesc un model contextual: planul
   exponentului este codat pe fiecare interval de scară a rândului, iar planul semnului și
   mantisei pe fiecare valoare a exponentului.
5. **Verificare.** Blob-urile poartă o sumă de control, manifestele poartă o sumă de control,
   fiecare segment decodat este comparat cu hash-ul său înregistrat, iar fiecare fișier
   restaurat sau transmis în flux este comparat cu hash-ul BLAKE3 al întregului fișier.
   Detalii: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Benchmark-uri

Economiile depind de conținut. Rezultate tipice fără pierderi, pe dtype: ponderile BF16
economisesc aproximativ 34%, FP8 (E4M3) aproximativ 17-18%, checkpoint-urile F32 aproximativ
19%, fișierele FP4 împachetate și cele cuantizate GGUF aproximativ 3-5%, iar tensorii comuni
mai multor checkpoint-uri sunt stocați o singură dată. O colecție mixtă de câteva sute de GB,
în care multe modele au tensori comuni, a economisit aproximativ 29% în total. Metodă,
precizări și comenzi de reproducere: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Model de siguranță

- Sursele sunt deschise doar pentru citire în timpul ingestiei.
- Fiecare scriere în depozit sau la o destinație trece printr-un fișier temporar căruia i se
  aplică fsync și care este redenumit la locul final; în caz de eșec nu rămâne nimic.
- Extragerea refuză să scrie într-o destinație nevidă.
- Eliberarea și reîmpachetarea refuză să acționeze când nu pot dovedi că depozitul conține
  octeții în cauză și indică fișierul care le-a oprit.
- Căile din arbore și țintele legăturilor simbolice sunt validate; legăturile trebuie să fie
  relative și să rămână în interiorul arborelui, iar nodurile de dispozitiv, socket-urile și
  fifo-urile sunt respinse.
- Fluxurile sunt valide numai dacă apelul returnează succes. Un consumator trebuie să arunce
  tot ce a primit atunci când fluxul raportează o eroare.
- Nu există acces la rețea și nicio descărcare automată a vreunui lucru.

<a id="documentation"></a>
## Documentație

| Document | Conținut |
|---|---|
| [docs/format.md](../format.md) | structura depozitului, manifeste, înregistrări de arbore, versionare |
| [docs/cli.md](../cli.md) | referința `cowctl` |
| [docs/library.md](../library.md) | API Rust |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | construirea lansărilor direct pe GPU |
| [docs/benchmarks.md](../benchmarks.md) | rezultate și reproducere |
| [docs/languages.md](../languages.md) | traduceri |

<a id="contributing"></a>
## Contribuții

Issue-urile și pull request-urile sunt binevenite. Păstrați modificările mici și concentrate,
adăugați teste care folosesc exclusiv date sintetice și asigurați-vă că `cargo fmt`,
`cargo clippy` și suita de teste trec. Nu includeți ponderi reale de model sau date private în
teste, issue-uri sau pull request-uri.

<a id="license"></a>
## Licență

Licență duală: AGPL-3.0-only sau o licență comercială (consultați
[LICENSE](../../LICENSE) și [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Licențele comerciale sunt emise prin
Chiron Courseworks (https://chironcourseworks.com).
