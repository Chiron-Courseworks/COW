<p align="center"><img src="../assets/cow-banner.svg" alt="COW" width="318"></p>

<div align="center">

*Compressed Open Weights (সংকুচিত ওপেন ওয়েট): মডেলের ওয়েট লসলেসভাবে সংরক্ষণ করুন, হুবহু একই বাইট পুনরুদ্ধার করুন, অথবা সরাসরি GPU-তে স্ট্রিম করুন।*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[দ্রুত শুরু](#quick-start)** • **[ইনস্টল](#install)** • **[কমান্ড লাইন](#command-line)** • **[লাইব্রেরি](#library)** • **[সরাসরি GPU-তে](#direct-to-gpu)** • **[বেঞ্চমার্ক](#benchmarks)** • **[অবদান](#contributing)** • **[লাইসেন্স](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • [العربية](README.ar.md) • **বাংলা** • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[সব ভাষা](../languages.md)

</div>

<a id="introduction"></a>

## ভূমিকা

মডেলের ওয়েট ফাইল আকারে বড় হয়, আর যে মেশিনে একাধিক চেকপয়েন্ট, ফাইন-টিউন ও কোয়ান্টাইজড ভ্যারিয়েন্ট রাখা থাকে, তার ডিস্কের বেশির ভাগ জায়গা চলে যায় এমন বাইটে যা পুনরাবৃত্ত হয় বা যাতে তথ্য খুব কম থাকে। COW (Compressed Open Weights) একটি Rust লাইব্রেরি এবং একটি কমান্ড-লাইন টুল `cowctl`, যা এই ফাইলগুলোকে একটি সংকুচিত, কনটেন্ট-অ্যাড্রেসড স্টোরে সংরক্ষণ করে এবং **বাইট-টু-বাইট** হুবহু ফিরিয়ে দেয়।

- **লসলেস।** স্টোর থেকে পুনরুদ্ধার করা প্রতিটি ফাইল যে ফাইল ভেতরে দেওয়া হয়েছিল তার সঙ্গে অভিন্ন। ইনজেস্টের সময় পুরো ফাইলের BLAKE3 হ্যাশ রেকর্ড করা হয় এবং প্রতিটি রিস্টোর ও প্রতিটি স্ট্রিমে তা যাচাই করা হয়।
- **শুধু লোকাল।** স্টোর হলো সাধারণ ফাইলের একটি ডিরেক্টরি। COW কোনো নেটওয়ার্ক সংযোগ খোলে না এবং কিছুই ডাউনলোড করে না।
- **ব্যর্থতায় বন্ধ (fail closed)।** অনুপস্থিত blob, নষ্ট সেগমেন্ট, ভুল চেকসাম বা হ্যাশ না মেলা একটি ত্রুটি, কখনোই নীরব প্রতিস্থাপন নয়। রিস্টোর প্রথমে একটি অস্থায়ী ফাইল বা ডিরেক্টরিতে লেখে এবং যাচাইয়ের পরেই সেটির নাম বদলে যথাস্থানে বসায়।
- **এক্সট্র্যাক্ট করা কপির প্রয়োজন নেই।** একই যাচাইকৃত বাইট কোনো কনজিউমারে (`cowctl tree-cat`, বা Rust স্ট্রিমিং API) স্ট্রিম করা যায়, ফলে ইনফারেন্স ইঞ্জিন ডিস্কে আগে একটি ডিকম্প্রেসড কপি না লিখেই ওয়েট সরাসরি GPU মেমরিতে লোড করতে পারে।

<a id="highlights"></a>

## প্রধান বৈশিষ্ট্য

- ফাইল, চেকপয়েন্ট ও মডেল জুড়ে অভিন্ন টেন্সরের সুনির্দিষ্ট ডিডুপ্লিকেশন।
- BF16, F16, F32 ও অন্যান্য মাল্টি-বাইট dtype-এর জন্য dtype-সচেতন বাইট-প্লেন বিভাজন এবং এনট্রপি কোডিং (rANS); BF16 ম্যাট্রিক্সের জন্য কনটেক্সট-মডেলড কোডিং।
- যেকোনো ফাইলে কাজ করে: safetensors ফাইল প্রতি টেন্সর ধরে ভাগ হয়, বাকি সবকিছু (GGUF, JSON, টোকেনাইজার, টেক্সট) একটিমাত্র সেগমেন্ট হিসেবে সংরক্ষিত হয়।
- সিমলিংক ও পারমিশনসহ সম্পূর্ণ ডিরেক্টরি ট্রি, যেমন Hugging Face ক্যাশ লেআউট।
- কনফিগারযোগ্য মেমরি বাজেটসহ সমান্তরাল ইনজেস্ট ও রিস্টোর।
- ওয়ার্কিং কপির জন্য এক্সট্র্যাক্ট, এডিট, রিপ্যাক ও রিলিজ ওয়ার্কফ্লো।
- স্ট্রিমিং API, যা কোনো সেগমেন্টের বাইট বের করার আগে সেটি যাচাই করে।
- স্ট্রিমিং পথের ওপর নির্মিত একটি vLLM লোড-ফরম্যাট প্লাগইন (`--load-format cow`)।

<a id="quick-start"></a>

## দ্রুত শুরু

```bash
# 1. বিল্ড করুন
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. একটি ডিরেক্টরি ট্রি ইনজেস্ট করুন (মডেল ফোল্ডার, Hugging Face ক্যাশ, যেকোনো কিছু)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. কী সংরক্ষিত আছে দেখুন
cowctl "$STORE" tree-ls my-models

# 4. একটি সংরক্ষিত ফাইল স্ট্রিম করুন এবং মূল ফাইলের সঙ্গে তুলনা করুন
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. পুরো ট্রি এক্সট্র্যাক্ট করুন (যথাস্থানে নাম বদলানোর আগে প্রতিটি ফাইল যাচাই করা হয়)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

ইনজেস্ট শুধু উৎস পড়ে; এটি কখনো উৎস পরিবর্তন বা মুছে ফেলে না। স্টোর নিয়ে সন্তুষ্ট হলে মূল ফাইলগুলো নিজে মুছে ফেলুন, অথবা এক্সট্র্যাক্ট করা কপি স্টোরের সঙ্গে মিলিয়ে দেখার পর সেটি আবার সরাতে তার ওপর `tree-release` ব্যবহার করুন।

<a id="install"></a>

## ইনস্টল

একটি স্টেবল Rust টুলচেইন প্রয়োজন।

```bash
git clone https://github.com/mdmurphy822/COW cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

অন্য কোনো Rust প্রজেক্ট থেকে COW ব্যবহার করতে `crates/cow`-এ থাকা `cow` ক্রেটের ওপর নির্ভর করুন।

vLLM প্লাগইনটি সাধারণ Python:

```bash
pip install ./python
```

pip ছাড়া প্লাগইন ইনস্টল করার জন্য [সরাসরি GPU-তে](../direct-to-gpu.md) দেখুন।

<a id="command-line"></a>

## কমান্ড লাইন

`cowctl <store-dir> <command> <args...>`

| কমান্ড | উদ্দেশ্য |
|---|---|
| `tree-ingest <name> <dir>` | একটি ডিরেক্টরি ট্রি সংরক্ষণ করুন |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | একটি ট্রি পুনর্গঠন করুন, ইচ্ছা হলে আংশিক |
| `tree-cat <name> <relpath>` | একটি সংরক্ষিত ফাইল stdout-এ স্ট্রিম করুন |
| `tree-ls <name>` | ফাইল ও সিমলিংক তালিকাভুক্ত করুন |
| `tree-has <name>` | ট্রি সংরক্ষিত থাকলে 0, না থাকলে 4 কোডসহ বেরিয়ে যায় |
| `tree-status <dest>` | এক্সট্র্যাক্ট করা ট্রির clean / modified / repacked অবস্থা |
| `tree-repack <dest>` | এক্সট্র্যাক্ট করা ট্রিতে করা সম্পাদনা সংরক্ষণ করুন |
| `tree-release <dest>` | নিরাপদে সংরক্ষিত একটি এক্সট্র্যাক্ট করা ট্রি মুছে ফেলুন |
| `file-ingest <name> <path>` | একটি ফাইল সংরক্ষণ করুন |
| `file-extract <name> <dest-dir>` | একটি ফাইল পুনরুদ্ধার করুন |

এক্সিট কোড: 0 সফল, 1 ত্রুটি, 3 প্রত্যাখ্যাত, 4 সংরক্ষিত নয়। সম্পূর্ণ রেফারেন্স: [docs/cli.md](../cli.md)।

<a id="library"></a>

## লাইব্রেরি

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

ক্রেটটি একক ফাইলের ইনজেস্ট, এক্সট্র্যাক্ট, রিপ্যাক ও রিলিজ, পুরো ট্রির সমতুল্য কাজ, যাচাইকৃত স্ট্রিমিং (`stream_tree_file`, `stream_safetensors`) এবং শুধু-হেডার ডিসকভারি (`safetensors_header`)-ও প্রদান করে। [docs/library.md](../library.md) দেখুন।

<a id="direct-to-gpu"></a>

## সরাসরি GPU-তে

ইনফারেন্স ইঞ্জিন সাধারণত ডিস্ক থেকে ওয়েট ফাইল পড়ে, ফলে সংকুচিত স্টোরটিকে আগে একটি দ্বিতীয় পূর্ণ কপিতে আনপ্যাক করতে হয়। এর বদলে COW প্রতিটি ফাইলের যাচাইকৃত বাইট ফাইলের ক্রমে, একবারে একটি টেন্সর করে, যা-ই সেগুলো ডিভাইসে আপলোড করে তার কাছে স্ট্রিম করতে পারে। কিছু এক্সট্র্যাক্ট হয় না, ডিস্ক দুবার ব্যবহৃত হয় না, আর কোল্ড বুটকে আনপ্যাক ধাপের জন্য অপেক্ষা করতে হয় না।

রিপোজিটরিতে একটি vLLM প্লাগইন রয়েছে যা এটি করে:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

ধাপে ধাপে রেসিপি, অন্যান্য ইঞ্জিনের জন্য Rust রেসিপি এবং সমস্যা-সমাধান সারণি [docs/direct-to-gpu.md](../direct-to-gpu.md)-এ আছে।

<a id="how-it-works"></a>

## এটি কীভাবে কাজ করে

1. **সেগমেন্টিং।** একটি safetensors ফাইল তার হেডার, প্রতিটি টেন্সর এবং যেকোনো প্যাডিং বা শেষের বাইটে ভাগ করা হয়। 16 MiB-এর চেয়ে বড় টেন্সর সারির সীমানায় খণ্ডে কাটা হয়। safetensors নয় এমন ফাইল একটি টাইপহীন সেগমেন্ট।
2. **সুনির্দিষ্ট ডিডুপ।** প্রতিটি সেগমেন্টের BLAKE3 হ্যাশ করা হয়। স্টোরে ইতিমধ্যে থাকা সেগমেন্ট (একই বাইট, একই dtype) আর লেখা হয় না, ফাইল জুড়ে এবং ট্রি জুড়েও।
3. **প্লেন বিভাজন।** মাল্টি-বাইট dtype বাইট প্লেনে ভাগ করা হয়, যাতে কম-এনট্রপির ফিল্ড (BF16 ও F32-এর এক্সপোনেন্ট) কোলাহলপূর্ণ ম্যান্টিসা বিট থেকে আলাদা থাকে।
4. **এনট্রপি কোডিং।** প্লেনগুলো চার-লেনের স্ট্যাটিক-টেবিল rANS কোডার দিয়ে কোড করা হয় অথবা সংরক্ষিত বাইট হিসেবে রাখা হয়। BF16 ম্যাট্রিক্স একটি কনটেক্সট মডেল ব্যবহার করে: এক্সপোনেন্ট প্লেন প্রতি সারি-স্কেল বিন অনুযায়ী কোড করা হয়, এবং সাইন ও ম্যান্টিসা প্লেন প্রতি এক্সপোনেন্ট মান অনুযায়ী।
5. **যাচাই।** blob-এ চেকসাম থাকে, ম্যানিফেস্টে চেকসাম থাকে, প্রতিটি ডিকোড করা সেগমেন্ট তার রেকর্ড করা হ্যাশের সঙ্গে তুলনা করা হয় এবং প্রতিটি পুনরুদ্ধার বা স্ট্রিম করা ফাইল তার পুরো-ফাইলের BLAKE3 হ্যাশের সঙ্গে তুলনা করা হয়। বিস্তারিত: [docs/format.md](../format.md)।

<a id="benchmarks"></a>

## বেঞ্চমার্ক

সাশ্রয় কনটেন্টের ওপর নির্ভর করে। dtype অনুযায়ী সাধারণ লসলেস ফলাফল: BF16 ওয়েটে প্রায় 34% সাশ্রয়, FP8 (E4M3)-এ প্রায় 17-18%, F32 চেকপয়েন্টে প্রায় 19%, প্যাকড FP4 ও GGUF-কোয়ান্টাইজড ফাইলে প্রায় 3-5%, এবং চেকপয়েন্টের মধ্যে ভাগ করা টেন্সর একবারই সংরক্ষিত হয়। কয়েক শ GB-এর একটি মিশ্র সংগ্রহ, যেখানে অনেক মডেল টেন্সর ভাগ করে, সব মিলিয়ে প্রায় 29% সাশ্রয় করেছে। পদ্ধতি, সতর্কতা ও পুনরুৎপাদনের কমান্ড: [docs/benchmarks.md](../benchmarks.md)।

<a id="safety-model"></a>

## নিরাপত্তা মডেল

- ইনজেস্টের সময় উৎসগুলো শুধু-পঠনযোগ্য (read-only) হিসেবে খোলা হয়।
- স্টোর বা গন্তব্যে প্রতিটি লেখা একটি অস্থায়ী ফাইলের মধ্য দিয়ে যায়, যেটিতে fsync করা হয় এবং নাম বদলে যথাস্থানে বসানো হয়; ব্যর্থ হলে কিছুই পড়ে থাকে না।
- এক্সট্র্যাকশন খালি নয় এমন গন্তব্যে লিখতে অস্বীকার করে।
- স্টোরে সংশ্লিষ্ট বাইট আছে তা প্রমাণ করতে না পারলে রিলিজ ও রিপ্যাক কাজ করতে অস্বীকার করে, এবং কোন ফাইল তাদের থামিয়েছে তা জানায়।
- ট্রির পাথ ও সিমলিংকের লক্ষ্য যাচাই করা হয়; লিংক অবশ্যই আপেক্ষিক হতে হবে এবং ট্রির ভেতরেই থাকতে হবে, আর ডিভাইস নোড, সকেট ও fifo প্রত্যাখ্যান করা হয়।
- কল সফলতা ফেরত দিলেই কেবল স্ট্রিম বৈধ। স্ট্রিম ত্রুটি জানালে কনজিউমারকে যা-কিছু পেয়েছে সব বাতিল করতে হবে।
- কোনো নেটওয়ার্ক অ্যাক্সেস নেই এবং কিছুই স্বয়ংক্রিয়ভাবে ডাউনলোড হয় না।

<a id="documentation"></a>

## ডকুমেন্টেশন

| ডকুমেন্ট | বিষয়বস্তু |
|---|---|
| [docs/format.md](../format.md) | স্টোর লেআউট, ম্যানিফেস্ট, ট্রি রেকর্ড, ভার্সনিং |
| [docs/cli.md](../cli.md) | `cowctl` রেফারেন্স |
| [docs/library.md](../library.md) | Rust API |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | সরাসরি GPU-তে লঞ্চ তৈরি করা |
| [docs/benchmarks.md](../benchmarks.md) | ফলাফল ও পুনরুৎপাদন |
| [docs/languages.md](../languages.md) | অনুবাদ |

<a id="contributing"></a>

## অবদান

Issue ও pull request স্বাগত। পরিবর্তন ছোট ও কেন্দ্রীভূত রাখুন, শুধু সিনথেটিক ডেটা ব্যবহার করে এমন টেস্ট যোগ করুন, এবং নিশ্চিত করুন যে `cargo fmt`, `cargo clippy` ও টেস্ট স্যুট পাস করছে। টেস্ট, issue বা pull request-এ আসল মডেল ওয়েট বা ব্যক্তিগত ডেটা অন্তর্ভুক্ত করবেন না।

<a id="license"></a>

## লাইসেন্স

AGPL-3.0-only অথবা একটি বাণিজ্যিক লাইসেন্সের অধীনে দ্বৈত-লাইসেন্সপ্রাপ্ত ([LICENSE](../../LICENSE) ও [COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md) দেখুন)। Copyright 2026 Chiron Courseworks LLC। বাণিজ্যিক লাইসেন্স Chiron Courseworks (https://chironcourseworks.com)-এর মাধ্যমে প্রদান করা হয়।
