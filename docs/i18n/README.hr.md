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

*Compressed Open Weights: pohranite težine modela bez gubitaka, vratite točne bajtove ili ih strujite izravno na GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Brzi početak](#quick-start)** • **[Instalacija](#install)** • **[CLI](#command-line)** • **[Biblioteka](#library)** • **[Izravno na GPU](#direct-to-gpu)** • **[Usporedna mjerenja](#benchmarks)** • **[Doprinos](#contributing)** • **[Licenca](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • **Hrvatski** • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Svi jezici](../languages.md)

</div>

<a id="introduction"></a>

## Uvod

Datoteke s težinama modela su velike, a računalo koje čuva nekoliko checkpointova, fine-tuned
modela i kvantiziranih varijanti troši većinu diska na bajtove koji se ponavljaju ili nose malo
informacija. COW (Compressed Open Weights) je Rust biblioteka i alat naredbenog retka, `cowctl`,
koji te datoteke pohranjuje u kompaktno spremište adresirano sadržajem i vraća ih **bajt po
bajt**.

- **Bez gubitaka.** Svaka datoteka vraćena iz spremišta identična je datoteci koja je u njega
  ušla. BLAKE3 hash cijele datoteke bilježi se pri unosu i provjerava pri svakom vraćanju i
  svakom streamu.
- **Samo lokalno.** Spremište je direktorij običnih datoteka. COW ne otvara mrežne veze i ništa
  ne preuzima.
- **Zatvoreno pri pogrešci (fail closed).** Nedostajući blob, oštećeni segment, pogrešan
  kontrolni zbroj ili neusklađenost hasha je pogreška, nikad tiha zamjena. Vraćanje piše u
  privremenu datoteku ili direktorij i preimenuje ga na odredište tek nakon provjere.
- **Izdvojena kopija nije potrebna.** Isti provjereni bajtovi mogu se strujiti potrošaču
  (`cowctl tree-cat` ili Rust API za streaming) kako bi inferencijski engine mogao učitavati
  težine izravno u GPU memoriju bez prethodnog zapisivanja raspakirane kopije na disk.

<a id="highlights"></a>

## Istaknuto

- Točna deduplikacija identičnih tenzora među datotekama, checkpointovima i modelima.
- Razdvajanje na bajtne ravnine i entropijsko kodiranje (rANS) svjesno dtypea za BF16, F16, F32 i
  druge višebajtne dtypeove; kodiranje s modeliranjem konteksta za BF16 matrice.
- Radi s bilo kojom datotekom: safetensors datoteke dijele se po tenzoru, sve ostalo (GGUF, JSON,
  tokenizatori, tekst) pohranjuje se kao jedan segment.
- Cijela stabla direktorija, uključujući simboličke veze i dozvole, poput rasporeda Hugging Face
  cachea.
- Paralelni unos i vraćanje s podesivim proračunom memorije.
- Tijek rada izdvajanja, uređivanja, ponovnog pakiranja i oslobađanja za radne kopije.
- API za streaming koji provjerava svaki segment prije nego što se njegovi bajtovi pošalju.
- Dodatak za format učitavanja vLLM (`--load-format cow`) izgrađen na putu streaminga.

<a id="quick-start"></a>

## Brzi početak

```bash
# 1. Izgradnja
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Unos stabla direktorija (mapa s modelima, Hugging Face cache, bilo što)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Pregled onoga što je pohranjeno
cowctl "$STORE" tree-ls my-models

# 4. Strujanje jedne pohranjene datoteke i usporedba s originalom
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Izdvajanje cijelog stabla (svaka datoteka provjerava se prije preimenovanja na odredište)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Unos samo čita izvor; nikad ga ne mijenja niti uklanja. Originale obrišite sami kad budete
zadovoljni spremištem ili upotrijebite `tree-release` na izdvojenoj kopiji kako biste je ponovno
uklonili nakon što je provjerena u odnosu na spremište.

<a id="install"></a>

## Instalacija

Zahtijeva stabilan Rust toolchain.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Za korištenje COW-a iz drugog Rust projekta dodajte ovisnost o crateu `cow` u `crates/cow`.

vLLM dodatak je običan Python:

```bash
pip install ./python
```

Pogledajte [Izravno na GPU](../direct-to-gpu.md) za instalaciju dodatka bez pipa.

<a id="command-line"></a>

## Naredbeni redak

`cowctl <store-dir> <command> <args...>`

| Naredba | Namjena |
|---|---|
| `tree-ingest <name> <dir>` | pohranjuje stablo direktorija |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | ponovno gradi stablo, po želji djelomično |
| `tree-cat <name> <relpath>` | struji jednu pohranjenu datoteku na stdout |
| `tree-ls <name>` | ispisuje datoteke i simboličke veze |
| `tree-has <name>` | izlazi s 0 kad je stablo pohranjeno, inače s 4 |
| `tree-status <dest>` | stanje clean / modified / repacked izdvojenog stabla |
| `tree-repack <dest>` | pohranjuje izmjene napravljene na izdvojenom stablu |
| `tree-release <dest>` | briše izdvojeno stablo koje je sigurno pohranjeno |
| `file-ingest <name> <path>` | pohranjuje jednu datoteku |
| `file-extract <name> <dest-dir>` | vraća jednu datoteku |

Izlazni kodovi: 0 uspjeh, 1 pogreška, 3 odbijeno, 4 nije pohranjeno. Cjelovita referenca:
[docs/cli.md](../cli.md).

<a id="library"></a>

## Biblioteka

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

Crate također izlaže unos, izdvajanje, ponovno pakiranje i oslobađanje pojedinačnih datoteka,
istovjetne operacije za cijela stabla, provjereni streaming (`stream_tree_file`,
`stream_safetensors`) i otkrivanje samo iz zaglavlja (`safetensors_header`). Pogledajte
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## Izravno na GPU

Inferencijski engine obično čita datoteke s težinama s diska, što znači da se komprimirano
spremište najprije mora raspakirati u drugu punu kopiju. COW umjesto toga može strujiti provjerene
bajtove svake datoteke, redoslijedom datoteke, jedan po jedan tenzor, onome što ih prenosi na
uređaj. Ništa se ne izdvaja, disk se ne koristi dvaput, a hladni start ne čeka korak raspakiranja.

Repozitorij uključuje vLLM dodatak koji to radi:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Postupak korak po korak, Rust recept za druge enginove i tablica za rješavanje problema nalaze se
u [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## Kako radi

1. **Segmentiranje.** Safetensors datoteka dijeli se na zaglavlje, svaki tenzor i eventualne
   bajtove popune ili završne bajtove. Tenzori veći od 16 MiB režu se na dijelove na granicama
   redaka. Datoteka koja nije safetensors jedan je netipizirani segment.
2. **Točna deduplikacija.** Svaki segment hashira se BLAKE3-om. Segment koji je već u spremištu
   (isti bajtovi, isti dtype) ne zapisuje se ponovno, među datotekama i među stablima.
3. **Razdvajanje na ravnine.** Višebajtni dtypeovi dijele se na bajtne ravnine tako da su polja
   niske entropije (eksponenti BF16 i F32) odvojena od šumnih bitova mantise.
4. **Entropijsko kodiranje.** Ravnine se kodiraju četverotračnim rANS koderom sa statičkom
   tablicom ili se zadržavaju kao pohranjeni bajtovi. BF16 matrice koriste model konteksta:
   ravnina eksponenta kodira se po binu skale retka, a ravnina predznaka i mantise po vrijednosti
   eksponenta.
5. **Provjera.** Blobovi nose kontrolni zbroj, manifesti nose kontrolni zbroj, svaki dekodirani
   segment uspoređuje se sa zabilježenim hashom, a svaka vraćena ili strujana datoteka uspoređuje
   se sa svojim BLAKE3 hashom cijele datoteke. Pojedinosti: [docs/format.md](../format.md).

<a id="benchmarks"></a>

## Usporedna mjerenja

Ušteda ovisi o sadržaju. Tipični rezultati bez gubitaka po dtypeu: BF16 težine uštede oko 34%,
FP8 (E4M3) oko 17-18%, F32 checkpointovi oko 19%, pakirane FP4 datoteke i datoteke kvantizirane
u GGUF oko 3-5%, a tenzori zajednički checkpointovima pohranjuju se jednom. Mješovita zbirka od
nekoliko stotina GB u kojoj mnogi modeli dijele tenzore uštedjela je ukupno oko 29%. Metoda,
napomene i naredbe za reprodukciju: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## Sigurnosni model

- Izvori se pri unosu otvaraju samo za čitanje.
- Svaki zapis u spremište ili na odredište prolazi kroz privremenu datoteku koja se sinkronizira
  s fsync i preimenuje na odredište; pri neuspjehu ništa ne ostaje.
- Izdvajanje odbija pisati u neprazno odredište.
- Oslobađanje i ponovno pakiranje odbijaju djelovati kad ne mogu dokazati da spremište sadrži
  dotične bajtove, i navode koja ih je datoteka zaustavila.
- Putovi u stablu i odredišta simboličkih veza se provjeravaju; veze moraju biti relativne i
  ostati unutar stabla, a čvorovi uređaja, utičnice i fifo-i odbijaju se.
- Streamovi vrijede samo ako poziv vrati uspjeh. Potrošač mora odbaciti sve što je primio kad
  stream prijavi pogrešku.
- Nema pristupa mreži niti automatskog preuzimanja ičega.

<a id="documentation"></a>

## Dokumentacija

| Dokument | Sadržaj |
|---|---|
| [docs/format.md](../format.md) | raspored spremišta, manifesti, zapisi stabala, verzioniranje |
| [docs/cli.md](../cli.md) | referenca za `cowctl` |
| [docs/library.md](../library.md) | Rust API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | izgradnja pokretanja izravno na GPU |
| [docs/benchmarks.md](../benchmarks.md) | rezultati i reprodukcija |
| [docs/languages.md](../languages.md) | prijevodi |

<a id="contributing"></a>

## Doprinos

Issuei i pull requestovi su dobrodošli. Održavajte izmjene malima i usredotočenima, dodajte
testove koji koriste samo sintetičke podatke i pobrinite se da `cargo fmt`, `cargo clippy` i
paket testova prolaze. Ne uključujte prave težine modela niti privatne podatke u testove, issuee
ili pull requestove.

<a id="license"></a>

## Licenca

Dvojno licencirano pod AGPL-3.0-only ili komercijalnom licencom (pogledajte
[LICENSE](../../LICENSE) i [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Komercijalne licence izdaju se putem
Chiron Courseworks (https://chironcourseworks.com).
