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

*Compressed Open Weights: salvesta mudelikaalud kadudeta, taasta täpsed baidid või voogedasta need otse GPU-sse.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Kiirstart](#quick-start)** • **[Paigaldus](#install)** • **[CLI](#command-line)** • **[Teek](#library)** • **[Otse GPU-sse](#direct-to-gpu)** • **[Võrdlustestid](#benchmarks)** • **[Kaasalöömine](#contributing)** • **[Litsents](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • **Eesti** • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Kõik keeled](../languages.md)

</div>

<a id="introduction"></a>
## Sissejuhatus

Mudelikaalude failid on suured ning masin, mis hoiab mitut kontrollpunkti, peenhäälestust
ja kvantiseeritud varianti, kulutab suurema osa kettast baitidele, mis kordavad end või
kannavad vähe teavet. COW (Compressed Open Weights) on Rusti teek ja käsurea tööriist
`cowctl`, mis salvestab need failid kompaktsesse sisuaadressitud hoidlasse ja annab need
tagasi **bait baidi haaval**.

- **Kadudeta.** Iga hoidlast taastatud fail on identne sinna sisestatud failiga. Terve faili
  BLAKE3 räsi salvestatakse sisselugemisel ning seda kontrollitakse iga taastamise ja iga
  voo puhul.
- **Ainult lokaalne.** Hoidla on tavaliste failide kataloog. COW ei ava võrguühendusi ega
  laadi midagi alla.
- **Tõrkel suletud.** Puuduv blob, rikutud segment, vale kontrollsumma või räsi mittevastavus
  on viga, mitte vaikne asendamine. Taastamine kirjutab ajutisse faili või kataloogi ja
  nimetab selle õigesse kohta ümber alles pärast kontrollimist.
- **Lahtipakitud koopiat pole vaja.** Samu kontrollitud baite saab voogedastada
  tarbijale (`cowctl tree-cat` või Rusti voogedastus-API), nii et järeldusmootor saab
  kaalud laadida otse GPU mällu, kirjutamata kõigepealt lahtipakitud koopiat kettale.

<a id="highlights"></a>
## Olulisemad omadused

- Identsete tensorite täpne deduplitseerimine failide, kontrollpunktide ja mudelite vahel.
- Andmetüübist (dtype) teadlik baidiplaanideks jagamine ja entroopiakodeerimine (rANS)
  BF16, F16, F32 ja teiste mitmebaidiste andmetüüpide jaoks; kontekstimudeliga kodeerimine
  BF16 maatriksitele.
- Töötab mis tahes failiga: safetensors-failid jaotatakse tensorite kaupa, kõik muu (GGUF,
  JSON, tokeniseerijad, tekst) salvestatakse ühe segmendina.
- Terved kataloogipuud, sealhulgas sümlingid ja õigused, näiteks Hugging Face'i
  vahemälu paigutus.
- Paralleelne sisselugemine ja taastamine seadistatava mälueelarvega.
- Töökoopiate lahtipakkimise, redigeerimise, ümberpakkimise ja vabastamise töövoog.
- Voogedastus-API, mis kontrollib iga segmendi enne selle baitide väljastamist.
- vLLM-i laadimisvormingu plugin (`--load-format cow`), mis põhineb voogedastuse teel.

<a id="quick-start"></a>
## Kiirstart

```bash
# 1. Ehita
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Loe sisse kataloogipuu (mudelikaust, Hugging Face'i vahemälu, mis tahes)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Vaata, mis on salvestatud
cowctl "$STORE" tree-ls my-models

# 4. Voogedasta üks salvestatud fail ja võrdle seda originaaliga
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Paki lahti kogu puu (iga fail kontrollitakse enne õigesse kohta ümbernimetamist)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Sisselugemine ainult loeb allikat; see ei muuda ega eemalda seda kunagi. Kustuta originaalid
ise, kui hoidlaga rahule jääd, või kasuta lahtipakitud koopial käsku `tree-release`, et see
pärast hoidlaga võrdlemist uuesti eemaldada.

<a id="install"></a>
## Paigaldus

Vajab stabiilset Rusti tööriistaketti.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

COW-i kasutamiseks teisest Rusti projektist lisa sõltuvuseks crate `cow` kataloogis `crates/cow`.

vLLM-i plugin on tavaline Python:

```bash
pip install ./python
```

Plugina paigaldamise kohta ilma pip-ita vaata jaotist [Otse GPU-sse](../direct-to-gpu.md).

<a id="command-line"></a>
## Käsurida

`cowctl <store-dir> <command> <args...>`

| Käsk | Otstarve |
|---|---|
| `tree-ingest <name> <dir>` | salvesta kataloogipuu |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | ehita puu uuesti üles, soovi korral osaliselt |
| `tree-cat <name> <relpath>` | voogedasta üks salvestatud fail standardväljundisse |
| `tree-ls <name>` | loetle failid ja sümlingid |
| `tree-has <name>` | lõpeb koodiga 0, kui puu on salvestatud, muidu 4 |
| `tree-status <dest>` | lahtipakitud puu olek clean / modified / repacked |
| `tree-repack <dest>` | salvesta lahtipakitud puus tehtud muudatused |
| `tree-release <dest>` | kustuta lahtipakitud puu, mis on turvaliselt salvestatud |
| `file-ingest <name> <path>` | salvesta üks fail |
| `file-extract <name> <dest-dir>` | taasta üks fail |

Väljumiskoodid: 0 õnnestus, 1 viga, 3 keeldutud, 4 pole salvestatud. Täielik viide:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Teek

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

Crate pakub ka üksikfaili sisselugemist, lahtipakkimist, ümberpakkimist ja vabastamist,
vastavaid funktsioone tervetele puudele, kontrollitud voogedastust (`stream_tree_file`,
`stream_safetensors`) ja ainult päisel põhinevat avastamist (`safetensors_header`). Vaata
[docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Otse GPU-sse

Järeldusmootor loeb kaalufaile tavaliselt kettalt, mis tähendab, et pakitud hoidla tuleb
kõigepealt lahti pakkida teiseks täielikuks koopiaks. COW saab selle asemel voogedastada iga
faili kontrollitud baidid faili järjekorras, ühe tensori kaupa, sellele, mis need
seadmesse üles laeb. Midagi ei pakita lahti, ketast ei kasutata kaks korda ja külmkäivitus
ei oota lahtipakkimise sammu.

Hoidla sisaldab vLLM-i pluginat, mis seda teeb:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Samm-sammuline juhend, Rusti juhend teiste mootorite jaoks ja tõrkeotsingu tabel on
failis [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Kuidas see töötab

1. **Segmenteerimine.** Safetensors-fail jaotatakse päiseks, igaks tensoriks ning
   täiteks või lõpubaitideks. Tensorid, mis on suuremad kui 16 MiB, lõigatakse tükkideks
   reapiiridel. Fail, mis pole safetensors, on üks tüüpimata segment.
2. **Täpne dedup.** Iga segmendi räsi arvutatakse BLAKE3-ga. Segmenti, mis on hoidlas
   juba olemas (samad baidid, sama andmetüüp), ei kirjutata uuesti, ei failide ega puude vahel.
3. **Plaanideks jagamine.** Mitmebaidised andmetüübid jagatakse baidiplaanideks, nii et
   madala entroopiaga väljad (BF16 ja F32 eksponendid) eraldatakse mürarikastest
   mantissibittidest.
4. **Entroopiakodeerimine.** Plaanid kodeeritakse nelja rajaga staatilise tabeliga rANS-kodeerijaga
   või jäetakse salvestatud baitidena. BF16 maatriksid kasutavad kontekstimudelit:
   eksponendiplaan kodeeritakse rea skaala korvi kaupa ning märgi- ja mantissiplaan
   eksponendi väärtuse kaupa.
5. **Kontrollimine.** Blobidel on kontrollsumma, manifestidel on kontrollsumma, iga
   dekodeeritud segmenti võrreldakse selle salvestatud räsiga ning iga taastatud või
   voogedastatud faili võrreldakse selle terve faili BLAKE3 räsiga. Üksikasjad: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Võrdlustestid

Kokkuhoid sõltub sisust. Tüüpilised kadudeta tulemused andmetüübi järgi: BF16 kaalud säästavad
umbes 34%, FP8 (E4M3) umbes 17-18%, F32 kontrollpunktid umbes 19%, pakitud FP4 ja
GGUF-kvantiseeritud failid umbes 3-5% ning kontrollpunktide vahel jagatud tensorid salvestatakse
üks kord. Mitusada GB suurune segakogu, kus paljud mudelid jagavad tensoreid, säästis
kokku umbes 29%. Meetod, märkused ja reprodutseerimiskäsud:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Turvamudel

- Allikad avatakse sisselugemise ajal ainult lugemiseks.
- Iga kirjutamine hoidlasse või sihtkohta toimub ajutise faili kaudu, mis
  fsync'itakse ja nimetatakse õigesse kohta ümber; tõrke korral ei jää midagi maha.
- Lahtipakkimine keeldub kirjutamast mittetühja sihtkohta.
- Vabastamine ja ümberpakkimine keelduvad tegutsemast, kui nad ei suuda tõestada, et hoidla
  sisaldab asjaomaseid baite, ning ütlevad, milline fail nad peatas.
- Puu teid ja sümlinkide sihtmärke valideeritakse; lingid peavad olema suhtelised ja jääma
  puu sisse, ning seadmesõlmed, sokklid ja fifod lükatakse tagasi.
- Voog on kehtiv ainult siis, kui kutse tagastab õnnestumise. Tarbija peab kõik saadu
  kõrvale heitma, kui voog teatab veast.
- Võrgujuurdepääsu pole ja midagi ei laeta automaatselt alla.

<a id="documentation"></a>
## Dokumentatsioon

| Dokument | Sisu |
|---|---|
| [docs/format.md](../format.md) | hoidla paigutus, manifestid, puukirjed, versioonimine |
| [docs/cli.md](../cli.md) | `cowctl` viide |
| [docs/library.md](../library.md) | Rusti API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | otse-GPU-sse käivituste ehitamine |
| [docs/benchmarks.md](../benchmarks.md) | tulemused ja reprodutseerimine |
| [docs/languages.md](../languages.md) | tõlked |

<a id="contributing"></a>
## Kaasalöömine

Probleemiraportid (issues) ja tõmbepäringud (pull requests) on teretulnud. Hoia muudatused väikesed ja
fokusseeritud, lisa teste, mis kasutavad ainult sünteetilisi andmeid, ning veendu, et `cargo fmt`,
`cargo clippy` ja testikomplekt läbivad. Ära lisa päris mudelikaalusid ega privaatseid andmeid
testidesse, probleemiraportitesse ega tõmbepäringutesse.

<a id="license"></a>
## Litsents

Kahe litsentsiga: AGPL-3.0-only või kommertslitsents (vt
[LICENSE](../../LICENSE) ja [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Kommertslitsentse väljastab
Chiron Courseworks (https://chironcourseworks.com).
