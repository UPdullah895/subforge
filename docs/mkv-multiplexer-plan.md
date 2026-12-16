# خطة Multiplexer وتحسينات واجهة المحرر — SubForge

> الحالة: خطة تنفيذ مقترحة، لم يُعدّل الكود بعد.
> الفرع: `feat/improvements`
> المرجع الخارجي: MKVToolNix GUI — أداة Multiplexer (وما حولها: Info / Header editor / Chapter editor)
> الهدف: نقل تجربة إدارة مسارات MKV من MKVToolNix GUI إلى SubForge بطريقة تناسب المحرر والـBatch، مع إصلاح مشاكل الواجهة المذكورة.

---

## 1. دراسة MKVToolNix GUI Multiplexer

### 1.1 ما الذي يقدمه MKVToolNix GUI؟

أداة Multiplexer في MKVToolNix ليست مجرد "دمج ترجمة". هي محرر كامل لملف Matroska:

| القدرة | كيف تعمل في MKVToolNix | الوضع الحالي في SubForge | ما نبنيه |
|---|---|---|---|
| إضافة عدة مصادر | Input tab: فيديو + صوت + ترجمات + فصول | مصدر واحد (فيديو المحرر) + ترجمة حالية | مصدر فيديو رئيسي + إضافة ملفات صوت/ترجمة/فصول كمصادر مستقلة |
| جدول المسارات | أعمدة: Codec, Type, Copy item, Language, Name, Default, Forced, Hearing impaired, Visual impaired, Original language, Commentary, Compression, Tags | `MuxDialog` فيه Checkbox للصوت والترجمة فقط | جدول كامل قابل للترتيب والطي، مع عمود Copy لكل مسار |
| الترتيب | سحب الصفوف لأعلى/لأسفل، والترتيب هو ترتيب `--track-order` في الإخراج | لا يوجد؛ الترتيب ثابت حسب المصدر | Drag & drop + أزرار Up/Down + حفظ الترتيب في الطلب |
| اللغة | حقل Language لكل مسار (ISO 639) | `und` أو لغة الترجمة الحالية فقط | حقل لغة لكل مسار + قائمة لغات + كشف تلقائي |
| اسم المسار | حقل Name لكل مسار | لا يوجد | اسم مخصص لكل صوت/ترجمة، مع افتراضي مقترح |
| Default / Forced | أعلام `Default track flag` و`Forced display flag` لكل مسار | لا يوجد | Checkboxes/حالات ثلاثية: Yes/No/Keep |
| أعلام أخرى | Hearing impaired, Visual impaired, Text descriptions, Original language, Commentary | لا يوجد | إظهارها في لوحة الخصائص (Properties) لكل مسار |
| خصائص المسار | Delay (ms), Stretch, Default duration/FPS, Timestamp file | لا يوجد | Phase 2: تأخير/Stretch/FPS; يُطبّق عبر mkvmerge |
| الفصول | تبويب Chapters: استيراد، تحرير، إضافة | يوجد داخل المحرر فقط وتطبيق بعد الدمج | نقلها لنموذج Multiplexer الموحد + استيراد ملف فصول |
| المرفقات | Attachments tab: خطوط، صور، MIME، اسم الملف | لا يوجد | Phase 4: عرض/إضافة/حذف مرفقات الفيديو الحالي |
| Tags | إضافة tags على مستوى الملف/المسار | لا يوجد | Phase 4: عارض/محرر Tags مبسط |
| الإخراج | Destination file + خيارات الحاوية (container) | حقل مسار بسيط | مسار الإخراج، خيارات الحاوية، منع الكتابة فوق المصدر |
| Job queue | إرسال jobs للخلفية، إيقاف/إلغاء/إعادة | يوجد job واحد مع progress/cancel | توحيده مع مولّد jobs الحالي في SubForge + طابور دائم |
| حفظ الإعدادات | ملف `.mtxcfg` لإعادة استخدام قائمة المصادر والإعدادات | لا يوجد | Presets محلية ("إعدادات دمج") |
| الضغط | لكل مسار (Compression) حسب نوع الحاوية | خيار ضغط عام للفيديو فقط | ضغط الفيديو مع AV1/HEVC/H.264 + GPU + حد CPU |
| أدوات مساعدة | Info tool (`mkvinfo`), Header editor (`mkvpropedit`), Chapter editor | لا يوجد | Phase 4: نافذة معلومات و"تعديل سريع بدون remux" |

### 1.2 أدوات MKVToolNix التي يجب أن نستخدمها

- **`mkvmerge`**: remux بدون إعادة ترميز، ويدعم:
  - `--track-order 0:0,0:1,1:0` لترتيب المسارات.
  - `--language 0:ara`, `--track-name 0:العربية`.
  - `--default-track-flag 0:yes`, `--forced-display-flag 0:yes`,
    `--hearing-impaired-flag`, `--visual-impaired-flag`,
    `--text-descriptions-flag`, `--original-language-flag`, `--commentary-flag`.
  - اختيار/رفض المسارات: `--audio-tracks`, `--subtitle-tracks`, `--no-audio`, `--no-subtitles`.
  - `--chapters file.xml`, `--attach-file`, `--tags`.
- **`mkvpropedit`**: تعديل خصائص ملف MKV **بدون remux**:
  - تغيير لغة/اسم/Default/Forced/أعلام/Default duration/Stretch.
  - مفيد جداً لو المستخدم عدّل لغة أو اسم أو Default فقط؛ لا يحتاج إعادة كتابة الملف.
- **`mkvinfo` / `mkvmerge -J`**: قراءة بنية الملف والمسارات والمرفقات بدقة.
- **`ffmpeg`**: فقط عند الحاجة لإعادة ترميز/ضغط، أو مصدر ليس MKV، أو دمج مسار خارجي مع ترميز.

### 1.3 قرار معماري مهم

SubForge حالياً يخلط بين:
1. **إعداد المحتوى** (أي مسار يدخل، بأي لغة واسم وأعلام وترتيب).
2. **تنفيذ الإخراج** (remux / ضغط / دمج).

الخطة تفصل بينهما:

```
Editor / Batch
   ↓
MuxPlan (JSON)  ← نواة جديدة مشتركة
   ↓
MuxEngine (Rust)
   ├── mkvmerge  (copy/remux + ترتيبات + أعلام + فصول + مرفقات)   ← الافتراضي
   ├── mkvpropedit (تعديل خصائص فقط بدون remux)                  ← المسار السريع
   └── ffmpeg (ضغط/إعادة ترميز + GPU + AV1)                      ← عند الضغط فقط
```

**`MuxPlan`** هو العقد الوحيد بين الواجهة والمحرك؛ Editor وBatch و"Mux workspace" كلها تبني نفس الهيكل.

---

## 2. النموذج المقترح (Data Model)

### 2.1 Rust — `src-tauri/src/mux/`

```rust
#[derive(Serialize, Deserialize, Clone)]
pub struct MuxSource {
    pub id: String,                 // "video" | "subtitle" | "audio-1" ...
    pub path: String,
    pub kind: String,               // video | audio | subtitle | chapters | attachment
    pub label: String,
    pub is_primary_video: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct MuxTrack {
    pub id: String,                 // ثابت داخل الواجهة
    pub source_id: String,
    pub source_index: usize,         // ffprobe/mkvmerge track id
    pub kind: String,               // video | audio | subtitle
    pub codec: String,
    pub enabled: bool,              // Copy item
    pub order: u32,                 // ترتيب الإخراج
    pub language: String,            // ISO 639-2 مثل ara/eng/und
    pub name: String,               // Track name
    pub default: Option<bool>,       // None = keep
    pub forced: Option<bool>,
    pub hearing_impaired: Option<bool>,
    pub visual_impaired: Option<bool>,
    pub original_language: Option<bool>,
    pub commentary: Option<bool>,
    pub text_descriptions: Option<bool>,
    pub delay_ms: i64,
    pub stretch: Option<f64>,
    pub default_duration_us: Option<u64>,
    pub tags: Vec<(String, String)>,
    pub compression: Option<TrackCompression>, // video only
    // معلومات قراءة فقط
    pub codec_long: Option<String>,
    pub channels: Option<u32>,
    pub bitrate: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct MuxPlan {
    pub sources: Vec<MuxSource>,
    pub tracks: Vec<MuxTrack>,      // بالترتيب المطلوب
    pub output_path: String,
    pub chapters: Vec<MergeChapter>,
    pub split: Option<SplitSpec>,
    pub compression: Option<VideoCompression>, // للفيديو فقط
    pub run_mode: RunMode,          // normal | idle | low_priority
}
```

### 2.2 Frontend — `src/components/mux/`

- `MuxWorkspace.vue` (أو modal كبير): التبويبات/الأقسام:
  - **المصادر** (قائمة مصادر، إضافة ملف/ترجمة، حذف مصدر).
  - **المسارات** (الجدول الكبير + إعادة الترتيب + Copy item).
  - **الخصائص** (لوحة يمين للمسار المحدد).
  - **الفصول** (استيراد/تعديل/إضافة).
  - **المرفقات** (Phase 4).
  - **الإخراج** (المسار + خيارات الحاوية + الضغط + التقدير).
- `MuxTrackTable.vue`:
  - أعمدة: الاسم/المصدر، النوع، Codec، Copy item، اللغة، اسم المسار، Default، Forced، الأعلام الإضافية، الحجم/البتريت، إجراءات.
  - Drag handle (6 نقاط) + Up/Down + تحديد متعدد + "تفعيل الكل/إلغاء الكل".
  - خلايا اللغة والاسم قابلة للتعديل المباشر (Inline) مع اقتراح تلقائي.
- `MuxTrackProperties.vue`: checkboxes للأعلام، Language combobox، Name، Tags، Delay/Stretch/FPS.
- `MuxOutputPanel.vue`: الضغط، GPU، CRF، Preset، CPU limit، الحجم المتوقع، بدء/إلغاء، Progress.
- `MediaInfoDialog.vue`: كل بيانات الفيديو في modal مستقل (مشروب في القسم 4).
- `CollapsibleSection.vue`: غلاف قابل للطي لكل قسم.
- `AppContextMenu.vue` + `VideoContextMenu.vue`.

### 2.3 أوامر Tauri المقترحة

- `mux_probe(request)` → `MuxProbeResponse` (مسارات كاملة + flags + chapters + attachments + capabilities).
- `mux_validate(plan)` → قائمة أخطاء/تحذيرات (مسار إخراج = مصدر، حذف كل مسارات الفيديو، لغة غير صالحة...).
- `mux_start(plan)` → `job_id`.
- `mux_cancel(job_id)` (يستخدم `cancel_job`).
- `mux_estimate(plan)` → الحجم المتوقع/البتريت.
- `mux_capabilities()` → Encoders المتاحة، GPU، AV1، عدد الأنوية.
- `video_probe_info(path)` → تفاصيل كاملة لنافذة معلومات الفيديو.

**الأهم:** المحرك يستقبل `MuxPlan` فقط. أي إضافة (Editor / Batch / Mux workspace) تستدعي نفس المحرك.

---

## 3. مراحل التنفيذ

### Phase 1 — نموذج المسارات وتحرير الخصائص (أساس Multiplexer)

**الملفات:**
- `src-tauri/src/mux/mod.rs` (جديد)
- `src-tauri/src/mux/probe.rs`, `plan.rs`, `engine.rs` (جديدة)
- `src-tauri/src/commands/mux.rs` (توسيع الحالي)
- `src-tauri/src/editor.rs` (إثراء `MediaInfo` بحقول المسارات)
- `src/components/mux/*` (جديدة)
- `src/components/editor/MuxDialog.vue` (إعادة استخدام داخل `MuxWorkspace`)

**الخطوات:**
1. إضافة `mux_probe` يقرأ المسارات بـ `ffprobe` + `mkvmerge -J` إن وُجد.
2. إضافة `flags` ناقصة في `MediaStream` والـ`EditorStream`: `forced`, `hearing_impaired`, `visual_impaired`, `commentary`, `original_language`, `text_descriptions`, `channels`, `bitrate`, `fps`.
3. جلب `mkvmerge --identify --json` لمعرفة `track id` الصحيح لكل مسار (لتفادي اختلاف ffprobe index عن mkvmerge id).
4. بناء `MuxTrackTable` مع إمكانية:
   - تفعيل/تعطيل Copy item.
   - سحب الصفوف لإعادة الترتيب (HTML5 DnD أو Pointer Events + placeholder).
   - Up/Down لكل صف.
   - تعديل اللغة والاسم مباشرة.
   - اختيار Default/Forced من قائمة (Yes / No / Keep).
5. ربط الاختيار بلوحة الخصائص يمين، وتحديث `MuxPlan` reactive.
6. اختبارات Unit لـ`MuxPlan` (ترتيب، أعلام، أسماء، لغات) + component tests للجدول.

**معيار القبول:**
- فتح فيديو فيه 10 مسارات يظهرها كلها، ويمكن حذف 8 منها، تغيير لغة واسم مسارين، جعل أحدهما Default، وسحب مسار الترجمة فوق الصوت.
- الخطة الناتجة تحتوي `order` و`language` و`name` و`default` الصحيحة.

---

### Phase 2 — محرك الإخراج الصحيح (mkvmerge + mkvpropedit + ffmpeg)

**الملفات:**
- `src-tauri/src/mux/engine.rs` في `src-tauri/src/mux/engine.rs`
- `crates/subforge-core/src/tools/mkvtoolnix.rs` (دوال جديدة)
- `crates/subforge-core/src/tools/ffmpeg.rs` (capabilities/encode)

**الخطوات:**
1. **مسار بدون إعادة ترميز (الافتراضي):**
   - بناء args لـ`mkvmerge` من `MuxPlan`:
     - `--track-order` من ترتيب الصفوف.
     - `--language`, `--track-name`, `--default-track-flag`, `--forced-display-flag`, وأعلام أخرى.
     - `--audio-tracks`/`--subtitle-tracks` أو حذف المسارات غير المفعّلة.
     - `--chapters` و`--attach-file` عند الحاجة.
   - تشغيل مع `--gui-mode` وقراءة progress (نفس أسلوب الحالي).
2. **المسار السريع للتعديل:** إذا كان الطلب يعدل فقط خصائص مسارات موجودة على **نفس الملف** (لغة/اسم/أعلام/Default/Forced) ولا يوجد إعادة ترتيب/إضافة/حذف، استخدم `mkvpropedit`:
   - `--edit track:a1 --set language=ara --set name=... --set flag-default=1 ...`
   - يوفر دقائق من إعادة الكتابة.
3. **مسار الضغط/إعادة الترميز:** ffmpeg مع `-map` حسب الترتيب، و`-disposition` للأعلام، و`-metadata:s:... language/title`.
4. **تحقق:** لا تسمح بـ`output_path == input path` إلا لمسار `mkvpropedit` الصريح؛ وإن كان الحذف/إعادة الترتيب للمصدر نفسه، استخدم ملفاً مؤقتاً ثم استبدال ذري.
5. إضافة اختبارات Rust لمولّد args لكل حالة (تعدد مصادر، حذف مسار، ترتيب، إضافة ترجمة، أعلام).

**معيار القبول:**
- دمج ملف فيه 10 لغات وإبقاء لغتين فقط، مع أسماء عربية وإنجليزية، Default للعربية، ينتج MKV بترتيب وخصائص صحيحة (التحقق عبر `mkvmerge -J` / `ffprobe`).

---

### Phase 3 — الضغط الذكي، GPU، AV1، وحد الاستهلاك

**الملفات:**
- `src-tauri/src/mux/capabilities.rs` (جديد)
- `src-tauri/src/commands/mux.rs`
- `src-tauri/src/mux/encode.rs` (جديد)
- `src/components/mux/MuxOutputPanel.vue`
- `src-tauri/src/commands/translate.rs` (لاحقاً لو أوحّدنا auto-merge).

**الخطوات:**
1. **كشف القدرات:**
   - `ffmpeg -hide_banner -encoders` → استخراج `libx264`, `libx265`, `libsvtav1`, `librav1e`, `av1_nvenc`, `hevc_nvenc`, `h264_nvenc`, `av1_qsv`, `hevc_vaapi`, `h264_vaapi`.
   - `ffmpeg -hwaccels` + `nvidia-smi`/`vainfo` إن وجدت → عرض "تم اكتشاف: NVIDIA RTX 3070 (NVENC)".
   - إرجاع `available`, `selected_device`, `reason` إن لم يتوفر GPU.
2. **AV1 / AV2:**
   - AV1: دعم `libsvtav1` (CPU، عملي) + `av1_nvenc`/`av1_qsv` عند توفرها.
   - AV2: لا يوجد مُرمّز AV2 مستقر في FFmpeg/الأدوات الحالية عادةً؛ نعرضه **معطلاً** مع نص "يتوفر عند إضافة مُرمّز AV2 إلى FFmpeg" بدل وهم المستخدم. عند إضافة encoder مستقبلاً يظهر تلقائياً من capabilities.
3. **إعدادات الضغط:**
   - مستويات جاهزة + Custom (Codec, CRF/CQ, Preset, GPU).
   - للـ NVENC استخدم `-rc vbr -cq` أو CQ المناسب بدل CRF.
   - تقدير الحجم بناءً على البتريت الحالي والمدة والدقة والمحتوى وCRF/preset، مع ملاحظة أنه تقديري، ثم الحجم الفعلي بعد الانتهاء.
4. **حد CPU بالنسبة المئوية:**
   - إدخال "الحد الأقصى لاستهلاك المعالج %" (10–100%) بدل عدد threads الخام.
   - التحويل إلى `threads = max(1, round(cores * percent / 100))` + `-filter_threads` وتقليص `-threads`.
   - على Unix إضافة `nice -n` حسب النسبةإن أمكن؛ للتحكم الدقيق اختيارياً `cpulimit`/cgroup في مرحلة لاحقة.
   - عرض توضيحي: "يستخدم حتى ~50% من أنوية المعالج".
5. **وضع الخمول (Idle mode):**
   - طابور jobs دائم يخزّن `MuxPlan` في `jobs.json` (أو الحالة الحالية) حتى يُستأنف بعد إعادة التشغيل.
   - كشف الخمول: Windows `GetLastInputInfo`، Linux logind/DBus idle أو XScreenSaver، macOS `CGEventSourceSecondsSinceLastEventType`؛ عبر أمر/process خلفي صغير.
   - عند الخمول: تشغيل/استئناف ffmpeg؛ عند نشاط المستخدم: إيقاف مؤقت (Unix `SIGSTOP/SIGCONT`؛ Windows Suspend/Resume process؛ أو إيقاف/إعادة تشغيل الحوسبة إن تعذّر).
   - خيار "Start when idle" + "Pause when I'm using the PC" مع مفتاح تشغيل/إيقاف.
6. **تقدير الحجم:** إضافة `estimate_mux` تقريبي قبل البدء؛ الناتج النهائي يُقرأ من حجم الملف بعد الانتهاء.

**معيار القبول:**
- تظهر البطاقة "GPU: NVIDIA RTX 3070" إذا كانت مدعومة.
- AV1 متاح إذا كان encoder موجوداً؛ AV2 غير قابل للاختيار مع توضيح.
- اختيار 30% يقيّد threads فعلياً ويُظهر التزاماً تقريبياً.
- زر "تشغيل وقت الخمول" يوقف/يستأنف الضغط تلقائياً حسب نشاط الجلسة (يختبر يدوياً).

---

### Phase 4 — أدوات MKVToolNix إضافية (خارج المحرر)

- **Info tool**: زر/نافذة `MediaInfoDialog` (معلومات الفيديو الكاملة + المسارات).
- **Header editor**: تعديل سريع للغة/اسم/Default/Forced للملف الحالي عبر `mkvpropedit` بدون remux (يُستخدم أيضاً من Phase 2).
- **Chapter editor**: استيراد/تصدير ملفات Chapters، قوالب Episode/Movie، تحرير مؤقت البداية/النهاية (موجود حالياً داخل المحرر؛ يُنقل لتبويب Mux).
- **Attachments**: عرض الخطوط/الصور داخل MKV، إضافة/حذف، تعيين MIME والاسم والوصف.
- **Tags**: tags على الملف/المسارات (Matroska tags).
- **Split mode**: تقسيم حسب الحجم/المدة/الفصول (mkvmerge `--split`).
- **Presets**: حفظ `.mtxcfg`-شبيه محلياً (JSON) لاستعادة المصادر/الترتيب/الخصائص على حلقات أخرى.
- **Job queue موحد**: كل Mux وBatch وCompression يعرض progress/cancel/retry في لوحة واحدة.

---

## 4. خطة إصلاحات الواجهة المذكورة في الرسالة

### 4.1 علامة الـCheckbox مائلة لأعلى اليسار
- **المكان:** `src/style.css` و`MuxDialog.vue` / أي `input[type="checkbox"]`.
- **السبب:** WebKitGTK يرسم `accent-accent` الأصلي مع baseline غير منتظم داخل flex/aspect.
- **الحل:** مكوّن/CSS موحّد:
  ```css
  input[type="checkbox"] {
    appearance: none;
    width: 14px; height: 14px;
    border: 1px solid var(--border);
    border-radius: 3px;
    display: inline-grid;
    place-content: center;
    flex: 0 0 14px;
    margin: 0;
    background: transparent;
  }
  input[type="checkbox"]:checked {
    background: var(--accent);
    border-color: var(--accent);
  }
  input[type="checkbox"]:checked::after {
    content: "";
    width: 8px; height: 8px;
    background: white;
    clip-path: polygon(14% 44%, 0 65%, 40% 100%, 100% 16%, 84% 0%, 39% 66%);
  }
  ```
- **القبول:** العلامة في المنتصف تماماً في كل الصفحات وفي حالات focus/disabled.

### 4.2 أزرار Selected cue تخرج عن الحدود في النوافذ الصغيرة
- **المكان:** `src/components/editor/CueInspector.vue`.
- **الحل:** جعل المجموعة `flex-wrap: wrap` مع `min-width: 0`، تحويل صفوف الأزرار إلى مجموعات منفصلة، تقليل paddings، ووضع `overflow: hidden` للأزرار، وفي عرض < 420px تتحول الأزرار إلى صفوف تحت الحقول. إضافة اختبار viewport ضيق (Hyprland floating 500px).
- **القبول:** لا يوجد horizontal overflow عند عرض 360px.

### 4.3 زر "بيانات الفيديو" في شريط الأدوات بدل قسم دائم
- إزالة/تعطيل `panels.media` من التخطيط الحالي.
- زر في `EditorToolbar.vue` (أيقونة Info) يفتح `MediaInfoDialog.vue` يعرض:
  - المسار، الحاوية، الحجم، البتريت الإجمالي، المدة.
  - الفيديو: Codec، الأبعاد، FPS، Bitrate.
  - الصوت/الترجمة: جدول بكل مسار (Codec، لغة، اسم، قنوات، Default/Forced، Bitrate).
- إضافة "نسخ المعلومات" اختياري.
- الاحتفاظ بزر View → Media info إن رغب المستخدم.

### 4.4 إضافة Marker إلى قائمة View
- إضافة `panels.markers` في `EditorView.vue` مع toggle في `EditorToolbar` (View menu)، وحفظه في `localStorage` مع باقي `panels`.
- عند الإخفاء: يختفي صف/علامات Marker من `Timeline.vue` (أو الأعلام من الـTimeline) دون حذف البيانات.

### 4.5 طي الأقسام (Collapsible Sections)
- إنشاء `src/components/CollapsibleSection.vue` مع header (عنوان + chevron + badge) وslot.
- تطبيقه على: `Selected cue`, `Subtitles`, `Chapters`, `Media info`, `Mux`, إعدادات القائمة اليمنى.
- حفظ حالة الطي في `localStorage` لكل قسم.
- جعل المحتوى الرئيسي (الفيديو + Timeline) يبقى في الأعلى؛ عند طي الأقسام اليمنى لا تدفع الفيديو.
- **القبول:** يمكن طي Chapters والوصول إلى Subtitles/الفيديو دون تمرير طويل.

### 4.6 ارتفاع صفوف جدول الترجمة
- **المكان:** `SubtitleTable.vue` و`EditorView.vue` (CSS `.editor-text`).
- **الحل:** تقليل padding الصف، وجعل `textarea` بارتفاع المحتوى:
  ```css
  .subtitle-text { field-sizing: content; min-height: 1.35em; max-height: 5.5em; line-height: 1.35; padding-block: 1px; }
  ```
  مع بديل JS (auto-resize) لو WebKit لا يدعم `field-sizing`. `rows="1"` افتراضياً.
- **القبول:** صف فيه كلمتان يأخذ ~28–32px بدل ~64px، والنصوص الطويلة تلتف وتبقى قابلة للتمرير داخل الخلية.

### 4.7 شريط تشغيل الفيديو + الفاصل
- إضافة `margin-top: 8px` و`border-radius` لشريط التحكم، وعدم التصاقه بحافة الفيديو.
- إزالة النص الدائم "Video size" من الفاصل:
  - الفاصل يصبح شريطاً رفيعاً (6–8px hit target) مع 3 نقاط (`⋮`) في المنتصف عبر pseudo-element/3 spans.
  - `title` فقط عند hover (tooltip "اسحب لتغيير حجم الفيديو")، وليس نصاً دائماً.
- **القبول:** لا نص دائم تحت الفيديو، ويمكن سحب الفاصل بسهولة.

### 4.8 وضع Fullscreen / Theater
- إخفاء شريط التحكم بعد 2.5 ثانية من عدم تحريك المؤشر أثناء التشغيل.
- `cursor: none` على حاوية الفيديو في fullscreen عند الإخفاء.
- إخفاء الشريط عند `mouseleave` من نافذة البرنامج بعد 3 ثوانٍ، وإظهاره عند `pointermove` أو `keydown`.
- إظهار الشريط دائماً عند الإيقاف المؤقت أو عند focus.
- إزالة أي شريط/مساحة سفلية زائدة في `.video-shell` عند fullscreen؛ جعل الفيديو `object-fit: contain` داخل كامل المساحة.
- زر **T**: استبداله بقائمة منسدلة مثل YouTube:
  - Off
  - الترجمة الحالية (الملف)
  - كل مسار ترجمة مضمّن/متاح في `subtitleChoices`
  - عند اختيار مسار لا يكون محمّلاً، استخراجه تلقائياً ثم فتحه في المحرر/العرض.
  - القائمة مرتبطة بجدول الترجمة واللغة المختارة.

### 4.9 القائمة السياقية (Right Click)
- إلغاء قائمة المتصفح الافتراضية في كل التطبيق عبر `contextmenu` handler.
- **على المناطق الفارغة:** قائمة ثيم التطبيق فيها عنصر واحد "إعادة تحميل الصفحة" (`window.location.reload()`) فقط، أو زر صغير في مكان مناسب؛ لا عناصر إضافية.
- **على الفيديو:** قائمة ثيم التطبيق فيها الأدوات الموجودة حالياً (Play/Pause, Mute/Volume, Subtitles track, Open external player, Fullscreen/theater, Copy current time, ... حسب المتاح).
- قائمة واحدة فقط في نفس الوقت؛ إغلاق الأخرى عند الفتح، منع التكرار.
- إغلاق عند النقر خارجها أو Escape؛ وإذا خرج المؤشر من نافذة البرنامج تُغلق بعد 3 ثوانٍ.
- لا تستخدم `position: fixed` داخل الـtransform containers؛ استخدم overlay `fixed inset-0` مع منع تمرير الخلفية.
- **القبول:** لا تظهر قائمة المتصفح الافتراضية، ولا تظهر قائمتان معاً، وتُغلق تلقائياً بعد 3 ثوانٍ من خروج المؤشر.

---

## 5. ترتيب الأولوية

| الأولوية | العمل | القيمة |
|---|---|---|
| P0 | مكوّن Checkbox + إصلاح CueInspector + جدول الترجمة + فاصل/شريط الفيديو | إصلاح فوري ملموس |
| P0 | نافذة Media Info + View > Marker + Collapsible Sections | تحرير أسرع |
| P0 | Right click context menus + Fullscreen controls + T track menu | تجربة استخدام يومية |
| P0 | MuxTrack model + Reorder/Default/Language/Name/Flags + mkvmerge engine | حل مشكلة المسارات الأساسية |
| P1 | الضغط: AV1 + GPU detection + حد CPU % + تقدير الحجم | توفير مساحة وأداء |
| P1 | Job queue/presets + Batch integration | اتساق البرنامج |
| P2 | Idle scheduling + pause/resume | تحسين متقدم |
| P2 | Attachments/Tags/Split/MKVToolNix Info & Header editor | اكتمال منصة MKV |

---

## 6. اختبارات ومعايير القبول العامة

- **Rust unit tests:** `mux::plan` للترتيب، الأعلام، اللغات، أسماء المسارات، اختيار المصادر، عدم الكتابة فوق المصدر، args mkvmerge/mkvpropedit/ffmpeg.
- **Frontend:** تدفق إعادة ترتيب الصفوف، تعديل لغة/اسم، Default/Forced، إخفاء Marker، طي الأقسام، Checkbox screenshot-like test، عرض ضيق 360px.
- **تكاملي:** ملف اختبار فيه 3 أصوات و3 ترجمات → إبقاء صوتين وترجمة واحدة مع ترتيبها فوق الصوت، تغيير اللغة والاسم وDefault، دمج، والتحقق عبر `mkvmerge -J` و`ffprobe` من أن كل شيء صحيح.
- **الضغط:** اختبار H.264، HEVC، AV1 (إن توفر encoder)، GPU إن وجد، حد CPU 30% ينتج threads صحيحة، وتقدير الحجم قريب من الفعلي بهامش معقول.
- **Fullscreen:** إخفاء الشريط/المؤشر بعد المهلة، إظهارهما بالحركة، غياب أي مساحة سفلية زائدة.
- **Context menus:** قائمة واحدة، عنصر Reload فقط في الفراغ، لا قائمة المتصفح، إغلاق 3 ثوانٍ بعد خروج المؤشر.

---

## 7. الملفات الرئيسية المتوقعة

```
src-tauri/src/mux/mod.rs              (جديد)
src-tauri/src/mux/probe.rs             (جديد)
src-tauri/src/mux/plan.rs              (جديد)
src-tauri/src/mux/engine.rs            (جديد)
src-tauri/src/commands/mux.rs          (توسيع)
src-tauri/src/editor.rs                (إثراء MediaInfo/المسارات)
src-tauri/src/lib.rs                   (تسجيل الأوامر)
crates/subforge-core/src/tools/mkvtoolnix.rs (args/خصائص)
crates/subforge-core/src/tools/ffmpeg.rs     (capabilities/encoders)
src/components/mux/*                   (جديد)
src/components/editor/MuxDialog.vue    (يستدعي workspace)
src/components/editor/MuxTrackTable.vue (جديد)
src/components/editor/MuxTrackProperties.vue (جديد)
src/components/editor/MediaInfoDialog.vue (جديد)
src/components/editor/CollapsibleSection.vue (جديد)
src/components/AppContextMenu.vue      (جديد)
src/components/VideoContextMenu.vue    (جديد)
src/components/editor/EditorToolbar.vue
src/components/editor/SubtitleTable.vue
src/components/editor/CueInspector.vue
src/components/editor/Timeline.vue
src/views/EditorView.vue
src/style.css
src/i18n/en.json / src/i18n/ar.json
```

---

## 8. أسئلة/قرارات مطلوبة قبل بدء Phase 4

1. هل نضيف نافذة Mux مستقلة في القائمة الرئيسية ("Mux") أم تبقى داخل Editor فقط؟  
   الاقتراح: تبقى داخل Editor كـ workspace، ويستطيع Batch فتحها كـ modal.
2. هل نسمح بتعديل الملف الحالي مباشرة (in-place) بعد نسخة احتياطية أم دائماً ملف إخراج جديد؟  
   الاقتراح: ملف إخراج جديد افتراضياً؛ in-place عبر mkvpropedit فقط بعد تأكيد.
3. AV2: نعرضه معطلاً حتى يتوفر encoder؛ لا نخترع خياراً وهمياً.
4. وضع الخمول: هل المطلوب إيقاف/استئناف تلقائي حسب نشاط المستخدم، أم جدولة تبدأ عند الخمول فقط؟  
   الاقتراح: الاثنان كخيارين منفصلين؛ يبدأ في Phase 2.5 بعد تثبيت الحد من CPU.
```
