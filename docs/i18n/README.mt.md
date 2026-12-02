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

*Compressed Open Weights: aħżen il-piżijiet tal-mudelli mingħajr telf, irrestawra l-bytes eżatti, jew ixxandar direttament lejn il-GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Bidu malajr](#quick-start)** • **[Installazzjoni](#install)** • **[CLI](#command-line)** • **[Librerija](#library)** • **[Direttament lejn il-GPU](#direct-to-gpu)** • **[Benchmarks](#benchmarks)** • **[Ikkontribwixxi](#contributing)** • **[Liċenzja](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • **Malti** • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Il-lingwi kollha](../languages.md)

</div>

<a id="introduction"></a>
## Introduzzjoni

Il-fajls tal-piżijiet tal-mudelli huma kbar, u magna li żżomm diversi checkpoints, fine-tunes u
varjanti kwantizzati tqatta' l-biċċa l-kbira tad-disk tagħha fuq bytes li jirrepetu jew li
jġorru ftit informazzjoni. COW (Compressed Open Weights) hija librerija tal-Rust u għodda tal-linja
tal-kmand, `cowctl`, li taħżen dawk il-fajls f'maħżen kompatt indirizzat skont il-kontenut u
tagħtihom lura **byte b'byte**.

- **Mingħajr telf.** Kull fajl irrestawrat mill-maħżen huwa identiku għall-fajl li daħal. L-hash
  BLAKE3 tal-fajl kollu jiġi rreġistrat waqt l-ingest u jiġi ċċekkjat f'kull restawr u f'kull stream.
- **Lokali biss.** Maħżen huwa direttorju ta' fajls sempliċi. COW ma jiftaħ ebda konnessjoni tan-netwerk
  u ma jniżżel xejn.
- **Jfalli magħluq.** Blob nieqes, segment korrott, checksum ħażin jew nuqqas ta' qbil tal-hash
  huwa żball, qatt sostituzzjoni siekta. Restawr jikteb f'fajl jew direttorju temporanju u jerġa'
  jsemmih fil-post tiegħu biss wara l-verifika.
- **Ma hemmx bżonn ta' kopja estratta.** L-istess bytes ivverifikati jistgħu jiġu stream-jati lil
  konsumatur (`cowctl tree-cat`, jew l-API tal-istreaming tal-Rust) biex magna tal-inferenza tkun
  tista' tgħabbi l-piżijiet direttament fil-memorja tal-GPU mingħajr ma tikteb l-ewwel kopja
  dekompressata fid-disk.

<a id="highlights"></a>
## Karatteristiċi ewlenin

- Dedupplikazzjoni eżatta ta' tensors identiċi bejn fajls, checkpoints u mudelli.
- Qsim f'pjani tal-bytes konxju tad-dtype u kodifikazzjoni tal-entropija (rANS) għal BF16, F16, F32
  u dtypes oħra multi-byte; kodifikazzjoni mmudellata bil-kuntest għal matriċi BF16.
- Jaħdem fuq kwalunkwe fajl: fajls safetensors jinqasmu għal kull tensor, kull ma jifdal (GGUF,
  JSON, tokenizers, test) jinħażen bħala segment wieħed.
- Siġar sħaħ ta' direttorji, inklużi symlinks u permessi, bħal-layout tal-cache ta' Hugging Face.
- Ingest u restawr parallel b'baġit tal-memorja konfigurabbli.
- Fluss ta' xogħol ta' estrazzjoni, editjar, repack u rilaxx għal kopji tax-xogħol.
- API tal-istreaming li tivverifika kull segment qabel ma jiġu emessi l-bytes tiegħu.
- Plugin tal-format tat-tagħbija tal-vLLM (`--load-format cow`) mibni fuq il-mogħdija tal-istreaming.

<a id="quick-start"></a>
## Bidu malajr

```bash
# 1. Ibni
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Ingest siġra ta' direttorji (folder ta' mudell, cache ta' Hugging Face, kwalunkwe ħaġa)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Spezzjona dak li hu maħżun
cowctl "$STORE" tree-ls my-models

# 4. Stream-ja fajl maħżun wieħed u qabbilu mal-oriġinal
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Estratta s-siġra kollha (kull fajl jiġi vverifikat qabel ir-rinomina fil-post)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

L-ingest jaqra biss is-sors; ma jimmodifikahx u ma jneħħihx qatt. Ħassar l-oriġinali int stess
meta tkun sodisfatt bil-maħżen, jew uża `tree-release` fuq kopja estratta biex terġa' tneħħiha
wara li tkun ġiet ivverifikata kontra l-maħżen.

<a id="install"></a>
## Installazzjoni

Teħtieġ toolchain tal-Rust stabbli.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Biex tuża COW minn proġett ieħor tal-Rust, dipendi fuq il-crate `cow` f'`crates/cow`.

Il-plugin tal-vLLM huwa Python sempliċi:

```bash
pip install ./python
```

Ara [Direttament lejn il-GPU](../direct-to-gpu.md) biex tinstalla l-plugin mingħajr pip.

<a id="command-line"></a>
## Linja tal-kmand

`cowctl <store-dir> <command> <args...>`

| Kmand | Skop |
|---|---|
| `tree-ingest <name> <dir>` | aħżen siġra ta' direttorji |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | erġa' ibni siġra, jekk trid parzjalment |
| `tree-cat <name> <relpath>` | stream-ja fajl maħżun wieħed lejn stdout |
| `tree-ls <name>` | elenka l-fajls u s-symlinks |
| `tree-has <name>` | joħroġ b'0 meta s-siġra tkun maħżuna, b'4 inkella |
| `tree-status <dest>` | l-istat clean / modified / repacked ta' siġra estratta |
| `tree-repack <dest>` | aħżen il-modifiki magħmula fuq siġra estratta |
| `tree-release <dest>` | ħassar siġra estratta li hija maħżuna b'mod sigur |
| `file-ingest <name> <path>` | aħżen fajl wieħed |
| `file-extract <name> <dest-dir>` | irrestawra fajl wieħed |

Kodiċijiet tal-ħruġ: 0 suċċess, 1 żball, 3 miċħud, 4 mhux maħżun. Referenza sħiħa:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Librerija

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

Il-crate tesponi wkoll ingest, estrazzjoni, repack u rilaxx ta' fajl wieħed, l-ekwivalenti għal
siġar sħaħ, streaming ivverifikat (`stream_tree_file`, `stream_safetensors`) u skoperta mill-header
biss (`safetensors_header`). Ara [docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Direttament lejn il-GPU

Magna tal-inferenza normalment taqra l-fajls tal-piżijiet mid-disk, li jfisser li l-maħżen
kompress irid jiġi mpakkjat l-ewwel f'kopja sħiħa oħra. Minflok, COW jista' jistreama l-bytes
ivverifikati ta' kull fajl bl-ordni tal-fajl, tensor wieħed kull darba, lil dak li jgħabbihom fuq
l-apparat. Xejn ma jiġi estratt, id-disk ma jintużax darbtejn, u l-bidu kiesaħ ma jistennax pass
ta' dekompressjoni.

Ir-repożitorju jiġi mal-plugin tal-vLLM li jagħmel dan:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Ir-riċetta pass pass, ir-riċetta tar-Rust għal magni oħra u tabella ta' soluzzjoni tal-problemi
jinsabu f'[docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>
## Kif jaħdem

1. **Segmentazzjoni.** Fajl safetensors jinqasam fl-header tiegħu, kull tensor, u kwalunkwe padding
   jew bytes tat-tmiem. Tensors akbar minn 16 MiB jinqatgħu f'biċċiet fuq il-konfini tar-ringieli.
   Fajl li mhuwiex safetensors huwa segment wieħed mingħajr tip.
2. **Dedup eżatt.** Kull segment jiġi hashjat b'BLAKE3. Segment li diġà jinsab fil-maħżen
   (l-istess bytes, l-istess dtype) ma jergax jinkiteb, bejn fajls u bejn siġar.
3. **Qsim f'pjani.** Dtypes multi-byte jinqasmu f'pjani tal-bytes sabiex l-oqsma b'entropija baxxa
   (l-esponenti BF16 u F32) jinfirdu mill-bits storbjużi tal-mantissa.
4. **Kodifikazzjoni tal-entropija.** Il-pjani jiġu kodifikati b'kodifikatur rANS b'erba' korsiji u
   tabella statika jew jinżammu bħala bytes maħżunin. Il-matriċi BF16 jużaw mudell tal-kuntest:
   il-pjan tal-esponent jiġi kodifikat għal kull bin tal-iskala tar-ringiela u l-pjan tas-sinjal
   u tal-mantissa għal kull valur tal-esponent.
5. **Verifika.** Il-blobs iġorru checksum, il-manifests iġorru checksum, kull segment dekodifikat
   jiġi mqabbel mal-hash irreġistrat tiegħu u kull fajl irrestawrat jew stream-jat jiġi mqabbel
   mal-hash BLAKE3 tal-fajl kollu tiegħu. Dettalji: [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Benchmarks

Il-iffrankar jiddependi mill-kontenut. Riżultati tipiċi mingħajr telf skont id-dtype: il-piżijiet BF16
jiffrankaw madwar 34%, FP8 (E4M3) madwar 17-18%, checkpoints F32 madwar 19%, FP4 ippakkjat u fajls
kwantizzati GGUF madwar 3-5%, u tensors maqsuma bejn checkpoints jinħażnu darba. Kollezzjoni mħallta
ta' diversi mijiet ta' GB li fiha ħafna mudelli jaqsmu tensors iffrankat madwar 29% b'mod ġenerali.
Metodu, avviżi u kmandi ta' riproduzzjoni: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Mudell tas-sigurtà

- Is-sorsi jinfetħu bil-qari biss waqt l-ingest.
- Kull kitba lejn il-maħżen jew lejn destinazzjoni tgħaddi minn fajl temporanju li jsir fsync u
  jerġa' jissemma fil-post tiegħu; f'każ ta' falliment ma jibqa' xejn.
- L-estrazzjoni tirrifjuta li tikteb ġo destinazzjoni mhux vojta.
- Ir-rilaxx u r-repack jirrifjutaw li jaġixxu meta ma jistgħux jippruvaw li l-maħżen iżomm il-bytes
  konċernati, u jgħidu liema fajl waqqafhom.
- Il-mogħdijiet tas-siġra u l-miri tas-symlinks jiġu vvalidati; il-links iridu jkunu relattivi u jibqgħu
  ġewwa s-siġra, u n-nodi tal-apparati, is-sockets u l-fifos jiġu miċħuda.
- L-istreams huma validi biss jekk is-sejħa tirritorna suċċess. Konsumatur irid jarmi dak kollu li
  rċieva meta l-istream jirrapporta żball.
- M'hemm l-ebda aċċess tan-netwerk u l-ebda download awtomatiku ta' xejn.

<a id="documentation"></a>
## Dokumentazzjoni

| Dokument | Kontenut |
|---|---|
| [docs/format.md](../format.md) | layout tal-maħżen, manifests, rekords tas-siġra, verżjonar |
| [docs/cli.md](../cli.md) | referenza ta' `cowctl` |
| [docs/library.md](../library.md) | API tar-Rust |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | bini ta' tnedijiet direttament lejn il-GPU |
| [docs/benchmarks.md](../benchmarks.md) | riżultati u riproduzzjoni |
| [docs/languages.md](../languages.md) | traduzzjonijiet |

<a id="contributing"></a>
## Ikkontribwixxi

Issues u pull requests huma milqugħin. Żomm il-bidliet żgħar u ffokati, żid testijiet li jużaw dejta
sintetika biss, u kun żgur li `cargo fmt`, `cargo clippy` u s-suite tat-testijiet jgħaddu. Tinkludix
piżijiet reali ta' mudelli jew dejta privata f'testijiet, issues jew pull requests.

<a id="license"></a>
## Liċenzja

Liċenzjat doppjament: AGPL-3.0-only jew liċenzja kummerċjali (ara
[LICENSE](../../LICENSE) u [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Il-liċenzji kummerċjali jinħarġu permezz ta'
Chiron Courseworks (https://chironcourseworks.com).
