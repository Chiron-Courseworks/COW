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

*Compressed Open Weights (الأوزان المفتوحة المضغوطة): خزّن أوزان النماذج دون فقدان، واستعد البايتات نفسها تمامًا، أو ابثّها مباشرةً إلى وحدة GPU.*

[![License](https://img.shields.io/badge/license-AGPL--3.0--only%20OR%20Commercial-blue)](https://chironcourseworks.com)
[![Rust](https://img.shields.io/badge/rust-1.87%2B-orange)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)](#install)

**[البدء السريع](#quick-start)** • **[التثبيت](#install)** • **[سطر الأوامر](#command-line)** • **[المكتبة](#library)** • **[مباشرةً إلى GPU](#direct-to-gpu)** • **[اختبارات الأداء](#benchmarks)** • **[المساهمة](#contributing)** • **[الترخيص](#license)**

[English](../../README.md) • [简体中文](README.zh-CN.md) • [हिन्दी](README.hi.md) • **العربية** • [বাংলা](README.bn.md) • [日本語](README.ja.md) • [한국어](README.ko.md) • [Español (España)](README.es.md) • [Español (Latinoamérica)](README.es-419.md) • [Português (Brasil)](README.pt-BR.md) • [Português (Portugal)](README.pt-PT.md) • [Français](README.fr.md) • [Deutsch](README.de.md) • [Italiano](README.it.md) • [Nederlands](README.nl.md) • [Polski](README.pl.md) • [Български](README.bg.md) • [Hrvatski](README.hr.md) • [Čeština](README.cs.md) • [Dansk](README.da.md) • [Eesti](README.et.md) • [Suomi](README.fi.md) • [Ελληνικά](README.el.md) • [Magyar](README.hu.md) • [Gaeilge](README.ga.md) • [Latviešu](README.lv.md) • [Lietuvių](README.lt.md) • [Malti](README.mt.md) • [Română](README.ro.md) • [Slovenčina](README.sk.md) • [Slovenščina](README.sl.md) • [Svenska](README.sv.md) • [Русский](README.ru.md) • [Українська](README.uk.md) • [Norsk bokmål](README.nb.md) • [Српски](README.sr.md) • [Català](README.ca.md) • [Türkçe](README.tr.md)

[كل اللغات](../languages.md)

</div>

<a id="introduction"></a>

## مقدمة

ملفات أوزان النماذج كبيرة الحجم، والجهاز الذي يحتفظ بعدة نقاط حفظ (checkpoints) ونسخ مضبوطة (fine-tunes) ونسخ مكمَّمة يُنفق معظم قرصه على بايتات متكررة أو قليلة المعلومات. COW (اختصار Compressed Open Weights) مكتبة Rust وأداة سطر أوامر هي `cowctl`، تحفظ هذه الملفات في مخزن مضغوط معنوَن بمحتواه، وتعيدها إليك **بايتًا ببايت**.

- **دون فقدان.** كل ملف يُستعاد من المخزن مطابق تمامًا للملف الذي أُدخل. يُسجَّل تجزئة BLAKE3 للملف بأكمله عند الاستيعاب، ويُتحقق منها عند كل استعادة وكل بثّ.
- **محلي فقط.** المخزن مجلد من الملفات العادية. لا يفتح COW أي اتصال شبكي ولا ينزّل شيئًا.
- **الإغلاق عند الفشل (fail closed).** أي blob مفقود أو مقطع تالف أو مجموع اختباري خاطئ أو عدم تطابق في التجزئة هو خطأ، وليس استبدالًا صامتًا. تكتب الاستعادة في ملف أو مجلد مؤقت ولا تعيد تسميته إلى موضعه إلا بعد التحقق.
- **لا حاجة إلى نسخة مستخرجة.** يمكن بثّ البايتات المتحقَّق منها نفسها إلى مستهلِك (`cowctl tree-cat` أو واجهة البثّ البرمجية في Rust) ليحمّل محرّك الاستدلال الأوزان مباشرةً في ذاكرة GPU دون أن يكتب أولًا نسخة غير مضغوطة على القرص.

<a id="highlights"></a>

## أبرز الميزات

- إزالة تكرار دقيقة للموترات (tensors) المتطابقة عبر الملفات ونقاط الحفظ والنماذج.
- تقسيم إلى مستويات بايت مراعٍ لنوع البيانات (dtype) وترميز إنتروبي (rANS) لأنواع BF16 وF16 وF32 وغيرها من الأنواع متعددة البايت؛ وترميز قائم على نمذجة السياق لمصفوفات BF16.
- يعمل مع أي ملف: تُقسَّم ملفات safetensors لكل موتر، ويُخزَّن كل ما عداها (GGUF وJSON والمُجزِّئات والنصوص) مقطعًا واحدًا.
- أشجار مجلدات كاملة، بما فيها الروابط الرمزية والأذونات، مثل بنية ذاكرة التخزين المؤقت لـ Hugging Face.
- استيعاب واستعادة متوازيان بميزانية ذاكرة قابلة للضبط.
- سير عمل للاستخراج والتحرير وإعادة التعبئة والتحرير (release) للنسخ العاملة.
- واجهة بثّ برمجية تتحقق من كل مقطع قبل إخراج بايتاته.
- إضافة (plugin) لصيغة التحميل في vLLM (`--load-format cow`) مبنية على مسار البثّ.

<a id="quick-start"></a>

## البدء السريع

```bash
# 1. البناء
cargo build --release
export PATH="$PWD/target/release:$PATH"

# 2. استيعاب شجرة مجلدات (مجلد نموذج، أو ذاكرة Hugging Face المؤقتة، أو أي شيء)
export STORE=/path/to/store
cowctl "$STORE" tree-ingest my-models /path/to/models

# 3. الاطلاع على ما هو مخزَّن
cowctl "$STORE" tree-ls my-models

# 4. بثّ ملف مخزَّن واحد ومقارنته بالأصل
cowctl "$STORE" tree-cat my-models some/file.safetensors | b3sum
b3sum /path/to/models/some/file.safetensors

# 5. استخراج الشجرة بأكملها (يُتحقق من كل ملف قبل إعادة تسميته إلى موضعه)
cowctl "$STORE" tree-extract my-models /path/to/restored
cowctl "$STORE" tree-status /path/to/restored
```

يقرأ الاستيعاب المصدر فقط؛ ولا يعدّله ولا يحذفه أبدًا. احذف الملفات الأصلية بنفسك متى اطمأننت إلى المخزن، أو استخدم `tree-release` على نسخة مستخرجة لإزالتها مجددًا بعد مطابقتها مع المخزن.

<a id="install"></a>

## التثبيت

يتطلب سلسلة أدوات Rust مستقرة.

```bash
git clone <repository-url> cow && cd cow
cargo build --release                     # target/release/cowctl
cargo install --path crates/cow --bin cowctl
```

لاستخدام COW من مشروع Rust آخر، أضف الاعتماد على الحزمة `cow` الموجودة في `crates/cow`.

إضافة vLLM مكتوبة بلغة Python الخالصة:

```bash
pip install ./python
```

راجع [مباشرةً إلى GPU](../direct-to-gpu.md) لتثبيت الإضافة دون pip.

<a id="command-line"></a>

## سطر الأوامر

`cowctl <store-dir> <command> <args...>`

| الأمر | الغرض |
|---|---|
| `tree-ingest <name> <dir>` | تخزين شجرة مجلدات |
| `tree-extract <name> <dest> [--exclude-suffix <suf>]...` | إعادة بناء شجرة، ويمكن أن يكون ذلك جزئيًا |
| `tree-cat <name> <relpath>` | بثّ ملف مخزَّن واحد إلى stdout |
| `tree-ls <name>` | سرد الملفات والروابط الرمزية |
| `tree-has <name>` | الخروج بالرمز 0 إذا كانت الشجرة مخزَّنة، وبالرمز 4 خلاف ذلك |
| `tree-status <dest>` | حالة شجرة مستخرجة: clean / modified / repacked |
| `tree-repack <dest>` | تخزين التعديلات التي أُجريت على شجرة مستخرجة |
| `tree-release <dest>` | حذف شجرة مستخرجة مخزَّنة بأمان |
| `file-ingest <name> <path>` | تخزين ملف واحد |
| `file-extract <name> <dest-dir>` | استعادة ملف واحد |

رموز الخروج: 0 نجاح، 1 خطأ، 3 مرفوض، 4 غير مخزَّن. المرجع الكامل: [docs/cli.md](../cli.md).

<a id="library"></a>

## المكتبة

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

تتيح الحزمة أيضًا استيعاب ملف منفرد واستخراجه وإعادة تعبئته وتحريره، ونظائر ذلك للأشجار الكاملة، والبثّ المتحقَّق منه (`stream_tree_file` و`stream_safetensors`)، والاستكشاف المقتصر على الترويسة (`safetensors_header`). راجع [docs/library.md](../library.md).

<a id="direct-to-gpu"></a>

## مباشرةً إلى GPU

يقرأ محرّك الاستدلال عادةً ملفات الأوزان من القرص، ما يعني أن المخزن المضغوط يجب فكّه أولًا في نسخة كاملة ثانية. أما COW فيستطيع بدلًا من ذلك بثّ البايتات المتحقَّق منها لكل ملف بترتيب الملف، موترًا واحدًا في كل مرة، إلى ما يرفعها إلى الجهاز. لا يُستخرج شيء، ولا يُستخدم القرص مرتين، ولا ينتظر الإقلاع البارد خطوة فكّ الضغط.

يتضمن المستودع إضافة vLLM تفعل ذلك:

```bash
vllm serve /path/to/model_dir --load-format cow \
  --model-loader-extra-config '{"store": "/path/to/store", "cowctl": "/path/to/cowctl"}'
```

الوصفة خطوة بخطوة، ووصفة Rust للمحرّكات الأخرى، وجدول استكشاف الأخطاء وإصلاحها موجودة في [docs/direct-to-gpu.md](../direct-to-gpu.md).

<a id="how-it-works"></a>

## آلية العمل

1. **التقسيم إلى مقاطع.** يُقسَّم ملف safetensors إلى ترويسته وكل موتر فيه وأي حشو أو بايتات لاحقة. تُقطَّع الموترات الأكبر من 16 MiB إلى أجزاء عند حدود الصفوف. أما الملف الذي ليس safetensors فهو مقطع واحد غير مصنَّف النوع.
2. **إزالة تكرار دقيقة.** تُحسب تجزئة BLAKE3 لكل مقطع. المقطع الموجود أصلًا في المخزن (البايتات نفسها، ونوع البيانات نفسه) لا يُكتب مرة أخرى، سواء عبر الملفات أو عبر الأشجار.
3. **تقسيم المستويات.** تُقسَّم أنواع البيانات متعددة البايت إلى مستويات بايت بحيث تُفصل الحقول منخفضة الإنتروبي (أسس BF16 وF32) عن بتات الجزء العشري (mantissa) كثيرة الضوضاء.
4. **الترميز الإنتروبي.** تُرمَّز المستويات بمُرمِّز rANS بجدول ثابت ذي أربعة مسارات، أو تُحفظ بايتات كما هي. تستخدم مصفوفات BF16 نموذج سياق: يُرمَّز مستوى الأس لكل شريحة من شرائح مقياس الصف، ويُرمَّز مستوى الإشارة والجزء العشري لكل قيمة أس.
5. **التحقق.** تحمل الـ blobs مجموعًا اختباريًا، وتحمل البيانات الوصفية (manifests) مجموعًا اختباريًا، ويُقارَن كل مقطع مفكوك بتجزئته المسجَّلة، ويُقارَن كل ملف مُستعاد أو مبثوث بتجزئة BLAKE3 للملف بأكمله. التفاصيل: [docs/format.md](../format.md).

<a id="benchmarks"></a>

## اختبارات الأداء

يعتمد التوفير على المحتوى. النتائج النموذجية دون فقدان بحسب نوع البيانات: توفّر أوزان BF16 نحو 34%، وFP8 (E4M3) نحو 17-18%، ونقاط حفظ F32 نحو 19%، وملفات FP4 المعبّأة والملفات المكمَّمة بصيغة GGUF نحو 3-5%، وتُخزَّن الموترات المشتركة بين نقاط الحفظ مرة واحدة فقط. وقد وفّرت مجموعة مختلطة من عدة مئات من الجيجابايت تتشارك فيها نماذج كثيرة الموترات نحو 29% إجمالًا. المنهجية والتحفظات وأوامر إعادة الإنتاج: [docs/benchmarks.md](../benchmarks.md).

<a id="safety-model"></a>

## نموذج الأمان

- تُفتح المصادر للقراءة فقط أثناء الاستيعاب.
- كل كتابة في المخزن أو في وجهة ما تمرّ عبر ملف مؤقت يُجرى له fsync ثم يُعاد تسميته إلى موضعه؛ وعند الفشل لا يبقى أي أثر.
- يرفض الاستخراج الكتابة في وجهة غير فارغة.
- يرفض التحرير (release) وإعادة التعبئة التنفيذ حين يعجزان عن إثبات أن المخزن يحتوي البايتات المعنية، ويذكران أي ملف أوقفهما.
- تُتحقق مسارات الشجرة ووجهات الروابط الرمزية؛ يجب أن تكون الروابط نسبية وأن تبقى داخل الشجرة، وتُرفض عُقد الأجهزة والمقابس (sockets) وملفات fifo.
- لا يكون البثّ صالحًا إلا إذا أعاد الاستدعاء نجاحًا. وعلى المستهلِك أن يتخلّص من كل ما استقبله حين يُبلغ البثّ عن خطأ.
- لا وصول إلى الشبكة ولا تنزيل تلقائي لأي شيء.

<a id="documentation"></a>

## التوثيق

| المستند | المحتوى |
|---|---|
| [docs/format.md](../format.md) | بنية المخزن، والبيانات الوصفية (manifests)، وسجلات الشجرة، وإدارة الإصدارات |
| [docs/cli.md](../cli.md) | مرجع `cowctl` |
| [docs/library.md](../library.md) | واجهة Rust البرمجية |
| [docs/direct-to-gpu.md](../direct-to-gpu.md) | بناء عمليات تشغيل مباشرة إلى GPU |
| [docs/benchmarks.md](../benchmarks.md) | النتائج وإعادة الإنتاج |
| [docs/languages.md](../languages.md) | الترجمات |

<a id="contributing"></a>

## المساهمة

نرحّب بالـ issues والـ pull requests. أبقِ التغييرات صغيرة ومحددة، وأضف اختبارات تستخدم بيانات اصطناعية فقط، وتأكد من نجاح `cargo fmt` و`cargo clippy` ومجموعة الاختبارات. لا تُدرج أوزان نماذج حقيقية ولا بيانات خاصة في الاختبارات أو الـ issues أو الـ pull requests.

<a id="license"></a>

## الترخيص

مرخَّص بترخيص مزدوج: AGPL-3.0-only أو ترخيص تجاري (راجع [LICENSE](../../LICENSE) و[COMMERCIAL-LICENSE.md](../../COMMERCIAL-LICENSE.md)). حقوق النشر 2026 Matthew D. Murphy. تُصدَر التراخيص التجارية عبر Chiron Courseworks (https://chironcourseworks.com).
