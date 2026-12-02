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

*Compressed Open Weights: przechowuj wagi modeli bezstratnie, odtwarzaj dokładne bajty lub przesyłaj je strumieniowo prosto do GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[Szybki start](#quick-start)** • **[Instalacja](#install)** • **[CLI](#command-line)** • **[Biblioteka](#library)** • **[Bezpośrednio do GPU](#direct-to-gpu)** • **[Benchmarki](#benchmarks)** • **[Współtworzenie](#contributing)** • **[Licencja](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • **Polski** • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[Wszystkie języki](../languages.md)

</div>

<a id="introduction"></a>

## Wprowadzenie

Pliki z wagami modeli są duże, a maszyna przechowująca kilka checkpointów, modeli fine-tuned i
wariantów skwantyzowanych zużywa większość dysku na bajty, które się powtarzają lub niosą niewiele
informacji. COW (Compressed Open Weights) to biblioteka Rust i narzędzie wiersza poleceń,
`cowctl`, które przechowuje te pliki w zwartym magazynie adresowanym zawartością i oddaje je
**bajt w bajt**.

- **Bezstratnie.** Każdy plik odtworzony z magazynu jest identyczny z plikiem, który do niego
  trafił. Skrót BLAKE3 całego pliku jest zapisywany przy imporcie i sprawdzany przy każdym
  odtworzeniu oraz każdym strumieniu.
- **Tylko lokalnie.** Magazyn to katalog zwykłych plików. COW nie otwiera połączeń sieciowych i
  niczego nie pobiera.
- **Domyślnie odmowa (fail closed).** Brakujący blob, uszkodzony segment, błędna suma kontrolna
  lub niezgodność skrótu to błąd, a nigdy ciche podstawienie. Odtwarzanie zapisuje do pliku lub
  katalogu tymczasowego i zmienia jego nazwę na docelową dopiero po weryfikacji.
- **Kopia wyodrębniona nie jest potrzebna.** Te same zweryfikowane bajty można przesłać
  strumieniowo do odbiorcy (`cowctl tree-cat` lub strumieniowe API w Rust), dzięki czemu silnik
  inferencji może ładować wagi bezpośrednio do pamięci GPU bez uprzedniego zapisywania
  rozpakowanej kopii na dysk.

<a id="highlights"></a>

## Najważniejsze cechy

- Dokładna deduplikacja identycznych tensorów w plikach, checkpointach i modelach.
- Rozdzielanie na płaszczyzny bajtów i kodowanie entropijne (rANS) uwzględniające dtype dla BF16,
  F16, F32 i innych wielobajtowych typów dtype; kodowanie z modelowaniem kontekstu dla macierzy
  BF16.
- Działa z dowolnym plikiem: pliki safetensors są dzielone na tensory, wszystko inne (GGUF, JSON,
  tokenizery, tekst) jest przechowywane jako pojedynczy segment.
- Całe drzewa katalogów, wraz z dowiązaniami symbolicznymi i uprawnieniami, na przykład układ
  pamięci podręcznej Hugging Face.
- Równoległy import i odtwarzanie z konfigurowalnym budżetem pamięci.
- Przepływ pracy: wyodrębnianie, edycja, ponowne pakowanie i zwalnianie dla kopii roboczych.
- Strumieniowe API, które weryfikuje każdy segment przed wyemitowaniem jego bajtów.
- Wtyczka formatu ładowania vLLM (`--load-format cow`) zbudowana na ścieżce strumieniowej.

<a id="quick-start"></a>

## Szybki start

```bash
# 1. Budowanie
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. Import drzewa katalogów (folder z modelami, pamięć podręczna Hugging Face, cokolwiek)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. Sprawdzenie, co jest przechowywane
cowctl "$STORE" tree-ls my-models

# 4. Przesłanie strumieniowo jednego przechowywanego pliku i porównanie z oryginałem
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. Wyodrębnienie całego drzewa (każdy plik jest weryfikowany przed zmianą nazwy na docelową)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

Import tylko odczytuje źródło; nigdy go nie modyfikuje ani nie usuwa. Oryginały usuń samodzielnie,
gdy będziesz zadowolony z magazynu, albo użyj `tree-release` na wyodrębnionej kopii, aby ją
ponownie usunąć po sprawdzeniu względem magazynu.

<a id="install"></a>

## Instalacja

Wymaga stabilnego toolchaina Rust.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

Aby użyć COW w innym projekcie Rust, dodaj zależność od crate'a `cow` z `crates/cow`.

Wtyczka vLLM to zwykły Python:

```bash
pip install ./python
```

Zobacz [Bezpośrednio do GPU](../direct-to-gpu.md), aby zainstalować wtyczkę bez pip.

<a id="command-line"></a>

## Wiersz poleceń

`cowctl <store-dir> <command> <args...>`

| Polecenie | Przeznaczenie |
|---|---|
| `tree-ingest <name> <dir>` | zapisuje drzewo katalogów w magazynie |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | odbudowuje drzewo, opcjonalnie częściowo |
| `tree-cat <name> <relpath>` | przesyła jeden przechowywany plik strumieniowo na stdout |
| `tree-ls <name>` | wyświetla pliki i dowiązania symboliczne |
| `tree-has <name>` | kończy z kodem 0, gdy drzewo jest w magazynie, w przeciwnym razie 4 |
| `tree-status <dest>` | stan clean / modified / repacked wyodrębnionego drzewa |
| `tree-repack <dest>` | zapisuje w magazynie zmiany wprowadzone w wyodrębnionym drzewie |
| `tree-release <dest>` | usuwa wyodrębnione drzewo, które jest bezpiecznie zapisane w magazynie |
| `file-ingest <name> <path>` | zapisuje jeden plik |
| `file-extract <name> <dest-dir>` | odtwarza jeden plik |

Kody wyjścia: 0 powodzenie, 1 błąd, 3 odmowa, 4 nie w magazynie. Pełna dokumentacja:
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

Crate udostępnia także import, wyodrębnianie, ponowne pakowanie i zwalnianie pojedynczych plików,
odpowiedniki dla całych drzew, zweryfikowane strumieniowanie (`stream_tree_file`,
`stream_safetensors`) oraz wykrywanie wyłącznie na podstawie nagłówka (`safetensors_header`).
Zobacz [docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## Bezpośrednio do GPU

Silnik inferencji zwykle odczytuje pliki wag z dysku, co oznacza, że skompresowany magazyn trzeba
najpierw rozpakować do drugiej pełnej kopii. COW może zamiast tego przesyłać zweryfikowane bajty
każdego pliku, w kolejności pliku, po jednym tensorze, do tego, co wgrywa je na urządzenie.
Niczego się nie wyodrębnia, dysk nie jest używany dwukrotnie, a zimny start nie czeka na etap
rozpakowywania.

Repozytorium zawiera wtyczkę vLLM, która to robi:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

Instrukcja krok po kroku, przepis w Rust dla innych silników i tabela rozwiązywania problemów
znajdują się w [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## Jak to działa

1. **Segmentacja.** Plik safetensors jest dzielony na nagłówek, każdy tensor oraz ewentualne bajty
   dopełnienia lub końcowe. Tensory większe niż 16 MiB są cięte na fragmenty na granicach wierszy.
   Plik, który nie jest safetensors, stanowi jeden segment bez typu.
2. **Dokładna deduplikacja.** Każdy segment jest haszowany algorytmem BLAKE3. Segment już obecny w
   magazynie (te same bajty, ten sam dtype) nie jest zapisywany ponownie, między plikami i
   drzewami.
3. **Rozdzielanie na płaszczyzny.** Wielobajtowe typy dtype są rozdzielane na płaszczyzny bajtów,
   tak aby pola o niskiej entropii (wykładniki BF16 i F32) były oddzielone od zaszumionych bitów
   mantysy.
4. **Kodowanie entropijne.** Płaszczyzny są kodowane czteropasmowym koderem rANS ze statyczną
   tablicą albo zachowywane jako bajty surowe. Macierze BF16 używają modelu kontekstowego:
   płaszczyzna wykładnika jest kodowana według przedziału skali wiersza, a płaszczyzna znaku i
   mantysy według wartości wykładnika.
5. **Weryfikacja.** Bloby mają sumę kontrolną, manifesty mają sumę kontrolną, każdy zdekodowany
   segment jest porównywany z zapisanym skrótem, a każdy odtworzony lub przesłany strumieniowo
   plik jest porównywany ze skrótem BLAKE3 całego pliku. Szczegóły: [docs/format.md](../format.md).

<a id="benchmarks"></a>

## Benchmarki

Oszczędności zależą od zawartości. Typowe wyniki bezstratne według dtype: wagi BF16 oszczędzają
około 34%, FP8 (E4M3) około 17-18%, checkpointy F32 około 19%, spakowane pliki FP4 i
skwantyzowane GGUF około 3-5%, a tensory współdzielone między checkpointami są przechowywane
jednokrotnie. Mieszana kolekcja licząca kilkaset GB, w której wiele modeli współdzieli tensory,
zaoszczędziła łącznie około 29%. Metoda, zastrzeżenia i polecenia do odtworzenia wyników:
[docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## Model bezpieczeństwa

- Źródła są podczas importu otwierane tylko do odczytu.
- Każdy zapis do magazynu lub do miejsca docelowego przechodzi przez plik tymczasowy, który jest
  synchronizowany przez fsync i przemianowywany na docelowy; w razie błędu nic nie pozostaje.
- Wyodrębnianie odmawia zapisu do niepustego miejsca docelowego.
- Zwalnianie i ponowne pakowanie odmawiają działania, gdy nie mogą udowodnić, że magazyn zawiera
  dane bajty, i podają, który plik je zatrzymał.
- Ścieżki w drzewie i cele dowiązań symbolicznych są walidowane; dowiązania muszą być względne i
  pozostawać wewnątrz drzewa, a węzły urządzeń, gniazda i kolejki FIFO są odrzucane.
- Strumienie są ważne tylko wtedy, gdy wywołanie zwróci powodzenie. Odbiorca musi odrzucić
  wszystko, co otrzymał, gdy strumień zgłosi błąd.
- Nie ma dostępu do sieci ani automatycznego pobierania czegokolwiek.

<a id="documentation"></a>

## Dokumentacja

| Dokument | Zawartość |
|---|---|
| [docs/format.md](../format.md) | układ magazynu, manifesty, rekordy drzew, wersjonowanie |
| [docs/cli.md](../cli.md) | dokumentacja `cowctl` |
| [docs/library.md](../library.md) | API Rust |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | budowanie uruchomień bezpośrednio do GPU |
| [docs/benchmarks.md](../benchmarks.md) | wyniki i odtwarzanie |
| [docs/languages.md](../languages.md) | tłumaczenia |

<a id="contributing"></a>

## Współtworzenie

Zgłoszenia (issues) i pull requesty są mile widziane. Utrzymuj zmiany małe i skupione, dodawaj
testy używające wyłącznie danych syntetycznych i upewnij się, że `cargo fmt`, `cargo clippy` oraz
zestaw testów przechodzą. Nie dołączaj prawdziwych wag modeli ani danych prywatnych do testów,
zgłoszeń ani pull requestów.

<a id="license"></a>

## Licencja

Podwójne licencjonowanie: AGPL-3.0-only lub licencja komercyjna (zobacz
[LICENSE](../../LICENSE) i [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)).
Copyright 2026 Matthew D. Murphy. Licencje komercyjne są wydawane za pośrednictwem
Chiron Courseworks (https://chironcourseworks.com).
