<p align="center"><img src="../assets/cow-banner.svg" alt="COW" width="318"></p>

<div align="center">

*Compressed Open Weights (संपीड़ित ओपन वेट्स): मॉडल वेट्स को लॉसलेस रूप में संग्रहीत करें, बिल्कुल वही बाइट्स पुनर्स्थापित करें, या उन्हें सीधे GPU में स्ट्रीम करें।*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[त्वरित शुरुआत](#quick-start)** • **[इंस्टॉल](#install)** • **[कमांड लाइन](#command-line)** • **[लाइब्रेरी](#library)** • **[सीधे GPU तक](#direct-to-gpu)** • **[बेंचमार्क](#benchmarks)** • **[योगदान](#contributing)** • **[लाइसेंस](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • **हिन्दी** • [العربية](README.ar.md) • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[सभी भाषाएँ](../languages.md)

</div>

<a id="introduction"></a>

## परिचय

मॉडल वेट फ़ाइलें बहुत बड़ी होती हैं, और जिस मशीन पर कई चेकपॉइंट, फ़ाइन-ट्यून और क्वांटाइज़्ड वेरिएंट रखे होते हैं, उसकी अधिकांश डिस्क ऐसे बाइट्स में खर्च हो जाती है जो दोहराए जाते हैं या जिनमें बहुत कम जानकारी होती है। COW (Compressed Open Weights) एक Rust लाइब्रेरी और कमांड-लाइन टूल `cowctl` है, जो इन फ़ाइलों को एक सघन, कंटेंट-एड्रेस्ड स्टोर में रखता है और उन्हें **बाइट-दर-बाइट** वैसा ही लौटा देता है।

- **लॉसलेस।** स्टोर से पुनर्स्थापित हर फ़ाइल उस फ़ाइल के समान होती है जो भीतर डाली गई थी। पूरी फ़ाइल का BLAKE3 हैश इनजेस्ट के समय दर्ज किया जाता है और हर रिस्टोर तथा हर स्ट्रीम पर जाँचा जाता है।
- **केवल लोकल।** स्टोर सामान्य फ़ाइलों की एक डायरेक्टरी है। COW कोई नेटवर्क कनेक्शन नहीं खोलता और कुछ भी डाउनलोड नहीं करता।
- **विफलता पर बंद (fail closed)।** गुम blob, दूषित सेगमेंट, गलत चेकसम या हैश का न मिलना एक त्रुटि है, कभी चुपचाप किया गया प्रतिस्थापन नहीं। रिस्टोर पहले अस्थायी फ़ाइल या डायरेक्टरी में लिखता है और सत्यापन के बाद ही उसे सही जगह पर नाम बदलकर रखता है।
- **निकाली हुई प्रति की आवश्यकता नहीं।** वही सत्यापित बाइट्स किसी उपभोक्ता (`cowctl tree-cat`, या Rust स्ट्रीमिंग API) तक स्ट्रीम किए जा सकते हैं, ताकि कोई इन्फ़रेंस इंजन डिस्क पर पहले अनकंप्रेस्ड प्रति लिखे बिना वेट्स को सीधे GPU मेमोरी में लोड कर सके।

<a id="highlights"></a>

## मुख्य विशेषताएँ

- फ़ाइलों, चेकपॉइंट और मॉडलों में समान टेंसरों का सटीक डिडुप्लिकेशन।
- BF16, F16, F32 और अन्य मल्टी-बाइट dtype के लिए dtype-अवेयर बाइट-प्लेन विभाजन और एंट्रॉपी कोडिंग (rANS); BF16 मैट्रिक्स के लिए कॉन्टेक्स्ट-मॉडल्ड कोडिंग।
- किसी भी फ़ाइल पर काम करता है: safetensors फ़ाइलें प्रति टेंसर विभाजित होती हैं, बाकी सब कुछ (GGUF, JSON, टोकनाइज़र, टेक्स्ट) एक ही सेगमेंट के रूप में संग्रहीत होता है।
- सिमलिंक और परमिशन सहित पूरे डायरेक्टरी ट्री, जैसे Hugging Face कैश लेआउट।
- कॉन्फ़िगर करने योग्य मेमोरी बजट के साथ समानांतर इनजेस्ट और रिस्टोर।
- वर्किंग कॉपी के लिए एक्सट्रैक्ट, एडिट, रीपैक और रिलीज़ वर्कफ़्लो।
- स्ट्रीमिंग API जो हर सेगमेंट के बाइट्स भेजने से पहले उसे सत्यापित करती है।
- स्ट्रीमिंग पथ पर बना vLLM लोड-फ़ॉर्मैट प्लगइन (`--load-format cow`)।

<a id="quick-start"></a>

## त्वरित शुरुआत

```bash
# 1. बिल्ड करें
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. एक डायरेक्टरी ट्री इनजेस्ट करें (कोई मॉडल फ़ोल्डर, Hugging Face कैश, कुछ भी)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. देखें कि क्या संग्रहीत है
cowctl "$STORE" tree-ls my-models

# 4. एक संग्रहीत फ़ाइल को स्ट्रीम करें और उसकी मूल फ़ाइल से तुलना करें
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. पूरा ट्री एक्सट्रैक्ट करें (हर फ़ाइल को सही जगह नाम बदलकर रखने से पहले सत्यापित किया जाता है)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

इनजेस्ट केवल स्रोत को पढ़ता है; वह उसे कभी संशोधित या हटाता नहीं है। जब आप स्टोर से संतुष्ट हो जाएँ तो मूल फ़ाइलें स्वयं हटा दें, या एक्सट्रैक्ट की गई प्रति को स्टोर से मिलान करने के बाद दोबारा हटाने के लिए उस पर `tree-release` का उपयोग करें।

<a id="install"></a>

## इंस्टॉल

एक स्टेबल Rust टूलचेन आवश्यक है।

```bash
git clone https://github.com/mdmurphy822/COW cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

किसी अन्य Rust प्रोजेक्ट से COW का उपयोग करने के लिए, `crates/cow` में मौजूद `cow` क्रेट पर निर्भर करें।

vLLM प्लगइन सादा Python है:

```bash
pip install ./python
```

pip के बिना प्लगइन इंस्टॉल करने के लिए [सीधे GPU तक](../direct-to-gpu.md) देखें।

<a id="command-line"></a>

## कमांड लाइन

`cowctl <store-dir> <command> <args...>`

| कमांड | उद्देश्य |
|---|---|
| `tree-ingest <name> <dir>` | डायरेक्टरी ट्री संग्रहीत करें |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | ट्री दोबारा बनाएँ, वैकल्पिक रूप से आंशिक |
| `tree-cat <name> <relpath>` | एक संग्रहीत फ़ाइल को stdout पर स्ट्रीम करें |
| `tree-ls <name>` | फ़ाइलें और सिमलिंक सूचीबद्ध करें |
| `tree-has <name>` | ट्री संग्रहीत होने पर 0, अन्यथा 4 के साथ बाहर निकलें |
| `tree-status <dest>` | एक्सट्रैक्ट किए गए ट्री की clean / modified / repacked स्थिति |
| `tree-repack <dest>` | एक्सट्रैक्ट किए गए ट्री में किए गए संपादन संग्रहीत करें |
| `tree-release <dest>` | सुरक्षित रूप से संग्रहीत एक्सट्रैक्ट किया गया ट्री हटाएँ |
| `file-ingest <name> <path>` | एक फ़ाइल संग्रहीत करें |
| `file-extract <name> <dest-dir>` | एक फ़ाइल पुनर्स्थापित करें |

एग्ज़िट कोड: 0 सफलता, 1 त्रुटि, 3 अस्वीकृत, 4 संग्रहीत नहीं। पूर्ण संदर्भ: [docs/cli.md](../cli.md)।

<a id="library"></a>

## लाइब्रेरी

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

यह क्रेट एकल फ़ाइल का इनजेस्ट, एक्सट्रैक्ट, रीपैक और रिलीज़, पूरे ट्री के समतुल्य कार्य, सत्यापित स्ट्रीमिंग (`stream_tree_file`, `stream_safetensors`) और केवल-हेडर डिस्कवरी (`safetensors_header`) भी उपलब्ध कराता है। [docs/library.md](../library.md) देखें।

<a id="direct-to-gpu"></a>

## सीधे GPU तक

इन्फ़रेंस इंजन आमतौर पर वेट फ़ाइलें डिस्क से पढ़ता है, जिसका अर्थ है कि संपीड़ित स्टोर को पहले दूसरी पूरी प्रति में अनपैक करना पड़ता है। इसके बजाय COW हर फ़ाइल के सत्यापित बाइट्स को फ़ाइल के क्रम में, एक बार में एक टेंसर, उस घटक तक स्ट्रीम कर सकता है जो उन्हें डिवाइस पर अपलोड करता है। कुछ भी एक्सट्रैक्ट नहीं होता, डिस्क दो बार इस्तेमाल नहीं होती, और कोल्ड बूट को अनपैक चरण की प्रतीक्षा नहीं करनी पड़ती।

रिपॉज़िटरी में एक vLLM प्लगइन शामिल है जो यह करता है:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

चरण-दर-चरण विधि, अन्य इंजनों के लिए Rust विधि और समस्या-निवारण तालिका [docs/direct-to-gpu.md](../direct-to-gpu.md) में हैं।

<a id="how-it-works"></a>

## यह कैसे काम करता है

1. **सेगमेंटिंग।** एक safetensors फ़ाइल को उसके हेडर, हर टेंसर और किसी भी पैडिंग या अंत के बाइट्स में बाँटा जाता है। 16 MiB से बड़े टेंसर पंक्ति की सीमाओं पर टुकड़ों में काटे जाते हैं। safetensors न होने वाली फ़ाइल एक अटाइप्ड सेगमेंट होती है।
2. **सटीक डिडुप्लिकेशन।** हर सेगमेंट का BLAKE3 से हैश बनाया जाता है। स्टोर में पहले से मौजूद सेगमेंट (समान बाइट्स, समान dtype) दोबारा नहीं लिखा जाता, चाहे फ़ाइलें अलग हों या ट्री।
3. **प्लेन विभाजन।** मल्टी-बाइट dtype को बाइट प्लेन में बाँटा जाता है ताकि कम-एंट्रॉपी वाले फ़ील्ड (BF16 और F32 के एक्सपोनेंट) शोर वाले मैंटिसा बिट्स से अलग हो जाएँ।
4. **एंट्रॉपी कोडिंग।** प्लेन को चार-लेन स्टैटिक-टेबल rANS कोडर से कोड किया जाता है या संग्रहीत बाइट्स के रूप में रखा जाता है। BF16 मैट्रिक्स एक कॉन्टेक्स्ट मॉडल का उपयोग करते हैं: एक्सपोनेंट प्लेन को प्रति पंक्ति-स्केल बिन के हिसाब से कोड किया जाता है, और साइन तथा मैंटिसा प्लेन को प्रति एक्सपोनेंट मान के हिसाब से।
5. **सत्यापन।** blob में चेकसम होता है, मैनिफ़ेस्ट में चेकसम होता है, हर डिकोड किए गए सेगमेंट की तुलना उसके दर्ज हैश से की जाती है, और हर पुनर्स्थापित या स्ट्रीम की गई फ़ाइल की तुलना उसके पूरी-फ़ाइल वाले BLAKE3 हैश से की जाती है। विवरण: [docs/format.md](../format.md)।

<a id="benchmarks"></a>

## बेंचमार्क

बचत सामग्री पर निर्भर करती है। dtype के अनुसार सामान्य लॉसलेस परिणाम: BF16 वेट्स में लगभग 34% की बचत, FP8 (E4M3) में लगभग 17-18%, F32 चेकपॉइंट में लगभग 19%, पैक्ड FP4 और GGUF-क्वांटाइज़्ड फ़ाइलों में लगभग 3-5%, और चेकपॉइंट के बीच साझा टेंसर केवल एक बार संग्रहीत होते हैं। कई सौ GB के मिश्रित संग्रह में, जिसमें कई मॉडल टेंसर साझा करते हैं, कुल मिलाकर लगभग 29% की बचत हुई। विधि, सावधानियाँ और पुनरुत्पादन कमांड: [docs/benchmarks.md](../benchmarks.md)।

<a id="safety-model"></a>

## सुरक्षा मॉडल

- इनजेस्ट के दौरान स्रोत केवल-पठन (read-only) मोड में खोले जाते हैं।
- स्टोर या गंतव्य पर हर लिखाई एक अस्थायी फ़ाइल से होकर गुज़रती है, जिसे fsync किया जाता है और फिर सही जगह नाम बदलकर रखा जाता है; विफलता पर कुछ भी पीछे नहीं रहता।
- एक्सट्रैक्शन किसी गैर-खाली गंतव्य में लिखने से मना कर देता है।
- रिलीज़ और रीपैक तब कार्रवाई करने से मना कर देते हैं जब वे यह सिद्ध नहीं कर सकते कि स्टोर में संबंधित बाइट्स मौजूद हैं, और बताते हैं कि किस फ़ाइल ने उन्हें रोका।
- ट्री के पथ और सिमलिंक के लक्ष्य सत्यापित किए जाते हैं; लिंक सापेक्ष होने चाहिए और ट्री के भीतर रहने चाहिए, और डिवाइस नोड, सॉकेट और fifo अस्वीकार किए जाते हैं।
- स्ट्रीम तभी मान्य हैं जब कॉल सफलता लौटाए। जब स्ट्रीम त्रुटि बताए, तो उपभोक्ता को प्राप्त सब कुछ त्याग देना चाहिए।
- कोई नेटवर्क एक्सेस नहीं है और किसी भी चीज़ का स्वचालित डाउनलोड नहीं होता।

<a id="documentation"></a>

## दस्तावेज़

| दस्तावेज़ | विषय-वस्तु |
|---|---|
| [docs/format.md](../format.md) | स्टोर का लेआउट, मैनिफ़ेस्ट, ट्री रिकॉर्ड, वर्ज़निंग |
| [docs/cli.md](../cli.md) | `cowctl` संदर्भ |
| [docs/library.md](../library.md) | Rust API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | सीधे GPU तक लॉन्च बनाना |
| [docs/benchmarks.md](../benchmarks.md) | परिणाम और पुनरुत्पादन |
| [docs/languages.md](../languages.md) | अनुवाद |

<a id="contributing"></a>

## योगदान

Issues और pull requests का स्वागत है। बदलाव छोटे और केंद्रित रखें, ऐसे टेस्ट जोड़ें जो केवल सिंथेटिक डेटा का उपयोग करें, और सुनिश्चित करें कि `cargo fmt`, `cargo clippy` और टेस्ट सूट पास हों। टेस्ट, issues या pull requests में असली मॉडल वेट्स या निजी डेटा शामिल न करें।

<a id="license"></a>

## लाइसेंस

AGPL-3.0-only या वाणिज्यिक लाइसेंस के अंतर्गत दोहरा-लाइसेंस प्राप्त ([LICENSE](../../LICENSE) और [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md) देखें)। Copyright 2026 Chiron Courseworks LLC। वाणिज्यिक लाइसेंस Chiron Courseworks (https://chironcourseworks.com) के माध्यम से जारी किए जाते हैं।
