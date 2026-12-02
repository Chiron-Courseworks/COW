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

*Compressed Open Weights: glabājiet modeļu svarus bez zudumiem, atjaunojiet precīzus baitus vai straumējiet tos tieši uz GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Ātrā sākšana](#quick-start)** • **[Instalēšana](#install)** • **[CLI](#command-line)** • **[Bibliotēka](#library)** • **[Tieši uz GPU](#direct-to-gpu)** • **[Veiktspējas testi](#benchmarks)** • **[Līdzdalība](#contributing)** • **[Licence](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • **Latviešu** • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Visas valodas](../languages.md)

</div>

<a id="introduction"></a>
## Ievads

Modeļu svaru faili ir lieli, un iekārta, kas glabā vairākus kontrolpunktus, precizētos modeļus
un kvantizētus variantus, lielāko daļu diska tērē baitiem, kas atkārtojas vai nes maz informācijas.
COW (Compressed Open Weights) ir Rust bibliotēka un komandrindas rīks `cowctl`, kas glabā šos
failus kompaktā, pēc satura adresētā krātuvē un atdod tos **baitu pa baitam**.

- **Bez zudumiem.** Katrs no krātuves atjaunotais fails ir identisks failam, kas tajā ievietots.
  Visa faila BLAKE3 jaucējkods tiek ierakstīts ielasīšanas laikā un pārbaudīts katrā atjaunošanā
  un katrā straumē.
- **Tikai lokāli.** Krātuve ir parastu failu direktorija. COW neatver tīkla savienojumus un
  neko nelejupielādē.
- **Kļūme aizver.** Trūkstošs blobs, bojāts segments, nepareiza kontrolsumma vai jaucējkoda
  neatbilstība ir kļūda, nevis kluss aizstājējs. Atjaunošana raksta pagaidu failā vai direktorijā
  un pārdēvē to vietā tikai pēc pārbaudes.
- **Izvilkta kopija nav vajadzīga.** Tos pašus pārbaudītos baitus var straumēt patērētājam
  (`cowctl tree-cat` vai Rust straumēšanas API), lai secināšanas dzinējs varētu ielādēt svarus
  tieši GPU atmiņā, vispirms neierakstot diskā izpakotu kopiju.

<a id="highlights"></a>
## Galvenās iezīmes

- Identisku tensoru precīza deduplicēšana starp failiem, kontrolpunktiem un modeļiem.
- Uz dtype balstīta sadalīšana baitu plaknēs un entropijas kodēšana (rANS) BF16, F16, F32 un
  citiem daudzbaitu dtype; konteksta modelēta kodēšana BF16 matricām.
- Darbojas ar jebkuru failu: safetensors faili tiek sadalīti pa tensoriem, viss pārējais (GGUF,
  JSON, tokenizētāji, teksts) tiek glabāts kā viens segments.
- Veseli direktoriju koki, ieskaitot simboliskās saites un atļaujas, piemēram, Hugging Face
  kešatmiņas struktūra.
- Paralēla ielasīšana un atjaunošana ar konfigurējamu atmiņas budžetu.
- Izvilkšanas, rediģēšanas, atkārtotas iepakošanas un atbrīvošanas darbplūsma darba kopijām.
- Straumēšanas API, kas pārbauda katru segmentu, pirms tā baiti tiek izvadīti.
- vLLM ielādes formāta spraudnis (`--load-format cow`), kas balstīts uz straumēšanas ceļu.

<a id="quick-start"></a>
## Ātrā sākšana

```bash
# 1. Būvēšana
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Ielasiet direktoriju koku (modeļu mapi, Hugging Face kešatmiņu, jebko)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Apskatiet, kas ir saglabāts
cowctl "$STORE" tree-ls my-models

# 4. Straumējiet vienu saglabātu failu un salīdziniet to ar oriģinālu
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Izvelciet visu koku (katrs fails tiek pārbaudīts pirms pārdēvēšanas vietā)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Ielasīšana tikai lasa avotu; tā nekad to nemaina un nenoņem. Izdzēsiet oriģinālus paši,
kad esat apmierināti ar krātuvi, vai izmantojiet `tree-release` uz izvilktas kopijas, lai to
atkal noņemtu pēc tam, kad tā pārbaudīta pret krātuvi.

<a id="install"></a>
## Instalēšana

Nepieciešams stabils Rust rīkkopums.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Lai izmantotu COW no cita Rust projekta, pievienojiet atkarībā crate `cow` no `crates/cow`.

vLLM spraudnis ir vienkāršs Python:

```bash
pip install ./python
```

Skatiet [Tieši uz GPU](../direct-to-gpu.md), lai instalētu spraudni bez pip.

<a id="command-line"></a>
## Komandrinda

`cowctl <store-dir> <command> <args...>`

| Komanda | Mērķis |
|---|---|
| `tree-ingest <name> <dir>` | saglabāt direktoriju koku |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | atjaunot koku, pēc izvēles daļēji |
| `tree-cat <name> <relpath>` | straumēt vienu saglabātu failu uz stdout |
| `tree-ls <name>` | uzskaitīt failus un simboliskās saites |
| `tree-has <name>` | beidzas ar 0, ja koks ir saglabāts, citādi ar 4 |
| `tree-status <dest>` | izvilkta koka stāvoklis clean / modified / repacked |
| `tree-repack <dest>` | saglabāt izvilktajā kokā veiktās izmaiņas |
| `tree-release <dest>` | dzēst izvilktu koku, kas ir droši saglabāts |
| `file-ingest <name> <path>` | saglabāt vienu failu |
| `file-extract <name> <dest-dir>` | atjaunot vienu failu |

Izejas kodi: 0 sekmīgi, 1 kļūda, 3 noraidīts, 4 nav saglabāts. Pilna atsauce:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Bibliotēka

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

Crate nodrošina arī atsevišķu failu ielasīšanu, izvilkšanu, atkārtotu iepakošanu un atbrīvošanu,
atbilstošās darbības veseliem kokiem, pārbaudītu straumēšanu (`stream_tree_file`,
`stream_safetensors`) un atklāšanu tikai pēc galvenes (`safetensors_header`). Skatiet
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Tieši uz GPU

Secināšanas dzinējs parasti nolasa svaru failus no diska, kas nozīmē, ka saspiestā krātuve
vispirms jāizpako otrā pilnā kopijā. COW tā vietā var straumēt katra faila pārbaudītos baitus
faila secībā, pa vienam tensoram, tam, kas tos augšupielādē ierīcē. Nekas netiek izvilkts,
disks netiek izmantots divreiz, un aukstā palaišana negaida izpakošanas soli.

Repozitorijs piegādā vLLM spraudni, kas to dara:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Soli pa solim apraksts, Rust apraksts citiem dzinējiem un problēmu novēršanas tabula ir
failā [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Kā tas darbojas

1. **Segmentēšana.** Safetensors fails tiek sadalīts galvenē, katrā tensorā un jebkurā
   papildinājumā vai noslēguma baitos. Tensori, kas lielāki par 16 MiB, tiek sagriezti
   gabalos pie rindu robežām. Fails, kas nav safetensors, ir viens netipizēts segments.
2. **Precīza dedup.** Katram segmentam tiek aprēķināts BLAKE3 jaucējkods. Segments, kas jau ir
   krātuvē (tie paši baiti, tas pats dtype), netiek rakstīts atkārtoti, ne starp failiem, ne starp kokiem.
3. **Sadalīšana plaknēs.** Daudzbaitu dtype tiek sadalīti baitu plaknēs, lai zemas entropijas
   lauki (BF16 un F32 eksponenti) tiktu atdalīti no trokšņainajiem mantisas bitiem.
4. **Entropijas kodēšana.** Plaknes tiek kodētas ar četru joslu statisko tabulu rANS kodētāju vai
   atstātas kā saglabāti baiti. BF16 matricas izmanto konteksta modeli: eksponentu plakne tiek
   kodēta pa rindas mēroga grozam, bet zīmes un mantisas plakne pa eksponenta vērtībai.
5. **Pārbaude.** Blobiem ir kontrolsumma, manifestiem ir kontrolsumma, katrs atkodētais segments
   tiek salīdzināts ar tā ierakstīto jaucējkodu, un katrs atjaunotais vai straumētais fails tiek
   salīdzināts ar tā visa faila BLAKE3 jaucējkodu. Detaļas: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Veiktspējas testi

Ietaupījums atkarīgs no satura. Tipiski rezultāti bez zudumiem pēc dtype: BF16 svari ietaupa
aptuveni 34%, FP8 (E4M3) aptuveni 17-18%, F32 kontrolpunkti aptuveni 19%, iepakots FP4 un
GGUF kvantizēti faili aptuveni 3-5%, un starp kontrolpunktiem kopīgie tensori tiek glabāti
vienu reizi. Jaukta kolekcija ar vairākiem simtiem GB, kurā daudzi modeļi kopīgo tensorus,
kopumā ietaupīja aptuveni 29%. Metode, piezīmes un reproducēšanas komandas:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Drošības modelis

- Avoti ielasīšanas laikā tiek atvērti tikai lasīšanai.
- Katrs ieraksts krātuvē vai galamērķī iet caur pagaidu failu, kas tiek fsync un pārdēvēts vietā;
  kļūmes gadījumā nekas netiek atstāts.
- Izvilkšana atsakās rakstīt netukšā galamērķī.
- Atbrīvošana un atkārtota iepakošana atsakās darboties, ja nevar pierādīt, ka krātuvē ir attiecīgie
  baiti, un nosauc failu, kas tās apturēja.
- Koka ceļi un simbolisko saišu mērķi tiek validēti; saitēm jābūt relatīvām un jāpaliek koka
  iekšienē, un ierīču mezgli, ligzdas (socket) un fifo tiek noraidīti.
- Straumes ir derīgas tikai tad, ja izsaukums atgriež sekmīgu rezultātu. Patērētājam jāizmet viss
  saņemtais, kad straume ziņo par kļūdu.
- Nav piekļuves tīklam un nekas netiek lejupielādēts automātiski.

<a id="documentation"></a>
## Dokumentācija

| Dokuments | Saturs |
|---|---|
| [docs/format.md](../format.md) | krātuves izkārtojums, manifesti, koka ieraksti, versiju veidošana |
| [docs/cli.md](../cli.md) | `cowctl` atsauce |
| [docs/library.md](../library.md) | Rust API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | tiešas GPU palaišanas izveide |
| [docs/benchmarks.md](../benchmarks.md) | rezultāti un reproducēšana |
| [docs/languages.md](../languages.md) | tulkojumi |

<a id="contributing"></a>
## Līdzdalība

Problēmu pieteikumi (issues) un izmaiņu pieprasījumi (pull requests) ir laipni gaidīti. Saglabājiet izmaiņas nelielas un
mērķtiecīgas, pievienojiet testus, kas izmanto tikai sintētiskus datus, un pārliecinieties, ka `cargo fmt`,
`cargo clippy` un testu komplekts iziet sekmīgi. Neiekļaujiet īstus modeļu svarus vai privātus datus
testos, problēmu pieteikumos vai izmaiņu pieprasījumos.

<a id="license"></a>
## Licence

Divējāda licence: AGPL-3.0-only vai komerciāla licence (skatiet
[LICENSE](../../LICENSE) un [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Komerciālās licences izsniedz
Chiron Courseworks (https://chironcourseworks.com).
