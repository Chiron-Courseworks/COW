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

*Compressed Open Weights: model ağırlıklarını kayıpsız saklayın, tam baytları geri yükleyin veya doğrudan GPU'ya akıtın.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Hızlı başlangıç](#quick-start)** • **[Kurulum](#install)** • **[CLI](#command-line)** • **[Kütüphane](#library)** • **[Doğrudan GPU'ya](#direct-to-gpu)** • **[Kıyaslamalar](#benchmarks)** • **[Katkıda bulunma](#contributing)** • **[Lisans](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • **Türkçe**

[Tüm diller](../languages.md)

</div>

<a id="introduction"></a>
## Giriş

Model ağırlık dosyaları büyüktür; birden fazla checkpoint, ince ayarlı (fine-tuned) ve
nicemlenmiş (quantized) varyantı barındıran bir makine, diskinin çoğunu tekrar eden veya az
bilgi taşıyan baytlara harcar. COW (Compressed Open Weights), bu dosyaları içerik adresli
kompakt bir depoda saklayan ve **bayt bayt** geri veren bir Rust kütüphanesi ve `cowctl`
adlı komut satırı aracıdır.

- **Kayıpsız.** Depodan geri yüklenen her dosya, içeri aktarılan dosyayla aynıdır. Dosyanın
  tamamının BLAKE3 özeti içe aktarma sırasında kaydedilir ve her geri yüklemede ve her akışta
  doğrulanır.
- **Yalnızca yerel.** Depo, düz dosyalardan oluşan bir dizindir. COW ağ bağlantısı açmaz ve
  hiçbir şey indirmez.
- **Güvenli şekilde başarısız olur (fail closed).** Eksik bir blob, bozuk bir segment, hatalı
  bir sağlama toplamı veya özet uyuşmazlığı bir hatadır; asla sessiz bir ikame değildir. Geri
  yükleme geçici bir dosyaya veya dizine yazar ve yalnızca doğrulamadan sonra yeniden
  adlandırarak yerine koyar.
- **Çıkarılmış kopya gerekmez.** Aynı doğrulanmış baytlar bir tüketiciye akıtılabilir
  (`cowctl tree-cat` veya Rust akış API'si); böylece bir çıkarım motoru, önce diske açılmış bir
  kopya yazmadan ağırlıkları doğrudan GPU belleğine yükleyebilir.

<a id="highlights"></a>
## Öne çıkanlar

- Dosyalar, checkpoint'ler ve modeller arasında özdeş tensörlerin tam tekilleştirilmesi.
- BF16, F16, F32 ve diğer çok baytlı dtype'lar için dtype farkındalıklı bayt düzlemi ayırma ve
  entropi kodlaması (rANS); BF16 matrisleri için bağlam modelli kodlama.
- Her dosyayla çalışır: safetensors dosyaları tensör başına bölünür, geri kalan her şey (GGUF,
  JSON, tokenizer'lar, metin) tek bir segment olarak saklanır.
- Sembolik bağlantılar ve izinler dahil tüm dizin ağaçları; örneğin bir Hugging Face önbellek
  düzeni.
- Yapılandırılabilir bellek bütçesiyle paralel içe aktarma ve geri yükleme.
- Çalışma kopyaları için çıkarma, düzenleme, yeniden paketleme ve serbest bırakma iş akışı.
- Baytlar yayılmadan önce her segmenti doğrulayan akış API'si.
- Akış yolu üzerine kurulu bir vLLM yükleme biçimi eklentisi (`--load-format cow`).

<a id="quick-start"></a>
## Hızlı başlangıç

```bash
# 1. Derle
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Bir dizin ağacını içe aktarın (bir model klasörü, bir Hugging Face önbelleği, herhangi bir şey)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Nelerin saklandığını inceleyin
cowctl "$STORE" tree-ls my-models

# 4. Saklanan bir dosyayı akıtın ve orijinaliyle karşılaştırın
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Ağacın tamamını çıkarın (her dosya yerine yeniden adlandırılmadan önce doğrulanır)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

İçe aktarma yalnızca kaynağı okur; onu asla değiştirmez veya silmez. Depodan memnun
kaldığınızda orijinalleri kendiniz silin ya da çıkarılmış bir kopyayı depoyla karşılaştırıp
doğruladıktan sonra yeniden kaldırmak için `tree-release` kullanın.

<a id="install"></a>
## Kurulum

Kararlı bir Rust araç zinciri gerektirir.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

COW'u başka bir Rust projesinden kullanmak için `crates/cow` içindeki `cow` crate'ine bağımlı
olun.

vLLM eklentisi saf Python'dur:

```bash
pip install ./python
```

Eklentiyi pip olmadan kurmak için [Doğrudan GPU'ya](../direct-to-gpu.md) bölümüne bakın.

<a id="command-line"></a>
## Komut satırı

`cowctl <store-dir> <command> <args...>`

| Komut | Amaç |
|---|---|
| `tree-ingest <name> <dir>` | bir dizin ağacını saklar |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | bir ağacı yeniden oluşturur, isteğe bağlı olarak kısmen |
| `tree-cat <name> <relpath>` | saklanan bir dosyayı stdout'a akıtır |
| `tree-ls <name>` | dosyaları ve sembolik bağlantıları listeler |
| `tree-has <name>` | ağaç saklıysa 0, değilse 4 koduyla çıkar |
| `tree-status <dest>` | çıkarılmış bir ağacın durumu: clean / modified / repacked |
| `tree-repack <dest>` | çıkarılmış ağaçta yapılan düzenlemeleri saklar |
| `tree-release <dest>` | güvenle saklanmış çıkarılmış bir ağacı siler |
| `file-ingest <name> <path>` | tek bir dosyayı saklar |
| `file-extract <name> <dest-dir>` | tek bir dosyayı geri yükler |

Çıkış kodları: 0 başarılı, 1 hata, 3 reddedildi, 4 saklanmamış. Tam başvuru:
[docs/cli.md](../cli.md).

<a id="library"></a>
## Kütüphane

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

Crate ayrıca tek dosya için içe aktarma, çıkarma, yeniden paketleme ve serbest bırakmayı,
tüm ağaç karşılıklarını, doğrulanmış akışı (`stream_tree_file`, `stream_safetensors`) ve
yalnızca başlıktan keşfi (`safetensors_header`) sunar. Bkz. [docs/library.md](../library.md).

<a id="direct-to-gpu"></a>
## Doğrudan GPU'ya

Bir çıkarım motoru normalde ağırlık dosyalarını diskten okur; bu da sıkıştırılmış deponun
önce ikinci bir tam kopyaya açılması gerektiği anlamına gelir. COW bunun yerine her dosyanın
doğrulanmış baytlarını dosya sırasıyla, her seferinde bir tensör olacak şekilde, onları
aygıta yükleyen herhangi bir bileşene akıtabilir. Hiçbir şey çıkarılmaz, disk iki kez
kullanılmaz ve soğuk açılış bir açma adımını beklemez.

Depo, bunu yapan bir vLLM eklentisiyle birlikte gelir:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Adım adım tarif, diğer motorlar için Rust tarifi ve bir sorun giderme tablosu
[docs/direct-to-gpu.md](../direct-to-gpu.md) içindedir.

<a id="how-it-works"></a>
## Nasıl çalışır

1. **Segmentlere ayırma.** Bir safetensors dosyası başlığına, her tensöre ve varsa dolgu ya da
   sondaki baytlara bölünür. 16 MiB'tan büyük tensörler satır sınırlarından parçalara kesilir.
   safetensors olmayan bir dosya tek bir türsüz segmenttir.
2. **Tam tekilleştirme.** Her segment BLAKE3 ile özetlenir. Depoda zaten bulunan bir segment
   (aynı baytlar, aynı dtype) dosyalar ve ağaçlar arasında bile yeniden yazılmaz.
3. **Düzlem ayırma.** Çok baytlı dtype'lar bayt düzlemlerine ayrılır; böylece düşük entropili
   alanlar (BF16 ve F32 üsleri) gürültülü mantis bitlerinden ayrılır.
4. **Entropi kodlaması.** Düzlemler dört şeritli, statik tablolu bir rANS kodlayıcıyla
   kodlanır veya saklanan bayt olarak bırakılır. BF16 matrisleri bir bağlam modeli kullanır:
   üs düzlemi satır ölçeği kutusu başına, işaret ve mantis düzlemi ise üs değeri başına
   kodlanır.
5. **Doğrulama.** Blob'lar bir sağlama toplamı taşır, manifestolar bir sağlama toplamı taşır,
   çözülen her segment kaydedilen özetiyle karşılaştırılır ve geri yüklenen ya da akıtılan her
   dosya, tüm dosyanın BLAKE3 özetiyle karşılaştırılır. Ayrıntılar:
   [docs/format.md](../format.md).

<a id="benchmarks"></a>
## Kıyaslamalar

Tasarruf içeriğe bağlıdır. dtype'a göre tipik kayıpsız sonuçlar: BF16 ağırlıkları yaklaşık
%34, FP8 (E4M3) yaklaşık %17-18, F32 checkpoint'leri yaklaşık %19, paketlenmiş FP4 ve
GGUF ile nicemlenmiş dosyalar yaklaşık %3-5 tasarruf sağlar; checkpoint'ler arasında paylaşılan
tensörler ise bir kez saklanır. Birçok modelin tensör paylaştığı, birkaç yüz GB'lık karma bir
koleksiyon genel olarak yaklaşık %29 tasarruf sağladı. Yöntem, uyarılar ve yeniden üretme
komutları: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>
## Güvenlik modeli

- Kaynaklar içe aktarma sırasında salt okunur olarak açılır.
- Depoya veya bir hedefe yapılan her yazma, fsync edilen ve yerine yeniden adlandırılan geçici
  bir dosyadan geçer; başarısızlık durumunda geride hiçbir şey kalmaz.
- Çıkarma, boş olmayan bir hedefe yazmayı reddeder.
- Serbest bırakma ve yeniden paketleme, deponun ilgili baytları içerdiğini kanıtlayamadıkları
  durumda işlem yapmayı reddeder ve onları hangi dosyanın durdurduğunu bildirir.
- Ağaç yolları ve sembolik bağlantı hedefleri doğrulanır; bağlantılar göreli olmalı ve ağacın
  içinde kalmalıdır; aygıt düğümleri, soketler ve fifo'lar reddedilir.
- Akışlar yalnızca çağrı başarı döndürürse geçerlidir. Akış bir hata bildirdiğinde tüketici,
  aldığı her şeyi atmalıdır.
- Ağ erişimi yoktur ve hiçbir şeyin otomatik indirilmesi yoktur.

<a id="documentation"></a>
## Belgeler

| Belge | İçerik |
|---|---|
| [docs/format.md](../format.md) | depo düzeni, manifestolar, ağaç kayıtları, sürümleme |
| [docs/cli.md](../cli.md) | `cowctl` başvurusu |
| [docs/library.md](../library.md) | Rust API'si |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | doğrudan GPU'ya başlatmalar oluşturma |
| [docs/benchmarks.md](../benchmarks.md) | sonuçlar ve yeniden üretme |
| [docs/languages.md](../languages.md) | çeviriler |

<a id="contributing"></a>
## Katkıda bulunma

Issue'lar ve pull request'ler memnuniyetle karşılanır. Değişiklikleri küçük ve odaklı tutun,
yalnızca sentetik veri kullanan testler ekleyin ve `cargo fmt`, `cargo clippy` ile test
paketinin geçtiğinden emin olun. Testlere, issue'lara veya pull request'lere gerçek model
ağırlıkları ya da özel veriler eklemeyin.

<a id="license"></a>
## Lisans

AGPL-3.0-only veya ticari lisans olmak üzere çifte lisanslıdır (bkz.
[LICENSE](../../LICENSE) ve [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Ticari lisanslar
Chiron Courseworks (https://chironcourseworks.com) aracılığıyla verilir.
