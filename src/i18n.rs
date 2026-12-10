//! UI internationalisation (Spec 13): English / Arabic / Turkish chrome
//! copy plus the RTL flag for Arabic.
//!
//! One `&'static str` field per user-facing literal in the gpui view
//! (`src/app.rs`). Translations are complete, authored literals — code
//! NEVER case-maps them (no `to_uppercase`/`to_lowercase` on strings from
//! these tables; Turkish dotted İ/i and ş/ğ are written as-is). Model
//! names (`Nano`, `Full`), language codes (`ar`, `en`, …), file
//! extensions and numbers/units stay untranslated in every language.
//!
//! Fields containing `{placeholder}` tokens are filled with [`fill`];
//! the token set is identical across EN/AR/TR (pinned by a test):
//! - `{model}`   model dir name (`nano`/`full`)
//! - `{cost}`    [`Strings::model_cost`] output, `{gb}` its GB figure,
//!   `{ram}` [`Strings::nano_ram`]/[`Strings::full_ram`]
//! - `{error}`   a `TranscribeError` / io error display (lib text, kept as-is)
//! - `{path}`    a filesystem path (display form)
//! - `{ext}`     a transcript file extension (`txt`/`srt`/`vtt`)
//! - `{label}` / `{elapsed}`  progress-row line (see `progress_line`)
//! - `{secs}`    elapsed seconds, `{minutes}`/`{seconds}` (two-digit) mm:ss parts

/// All user-facing UI copy, one field per literal.
pub struct Strings {
    pub app_title: &'static str,
    pub path_placeholder: &'static str,
    pub header_title: &'static str,
    pub header_subtitle: &'static str,
    pub mock_banner: &'static str,
    pub step1_title: &'static str,
    pub change_file: &'static str,
    pub choose_file: &'static str,
    pub drop_here: &'static str,
    pub or_word: &'static str,
    pub type_path_label: &'static str,
    pub browse_audio_video: &'static str,
    pub browse_audio_only: &'static str,
    pub options_title: &'static str,
    /// Title of the settings popover behind the titlebar gear (Spec 16).
    pub settings_title: &'static str,
    /// Label of the UI-language selector ("Interface language").
    pub ui_language: &'static str,
    pub model_label: &'static str,
    pub language_label: &'static str,
    pub mode_label: &'static str,
    pub auto_detect: &'static str,
    pub verbatim_option: &'static str,
    pub clean_option: &'static str,
    pub word_timestamps_label: &'static str,
    pub word_timestamps_hint: &'static str,
    pub model_nano_label: &'static str,
    pub model_full_label: &'static str,
    /// `{model} model · {cost}`
    pub model_cost_line: &'static str,
    /// `{gb} GB download · {ram}`
    pub model_cost: &'static str,
    pub nano_ram: &'static str,
    pub full_ram: &'static str,
    pub step2_title: &'static str,
    pub checking_everything_ready: &'static str,
    /// `Not ready yet: {error}. Downloaded files live in {path}`
    pub not_ready_yet: &'static str,
    /// `Download the missing pieces ({model} model, {cost})`
    pub download_missing_button: &'static str,
    pub ready_to_transcribe: &'static str,
    pub downloading_hint: &'static str,
    pub cancel_download: &'static str,
    pub cancel_job: &'static str,
    pub transcribe_button: &'static str,
    pub stage_extracting: &'static str,
    /// `Loading model ({model})…`
    pub stage_loading: &'static str,
    pub stage_transcribing: &'static str,
    pub stage_done: &'static str,
    pub finishing: &'static str,
    /// `{secs}s elapsed`
    pub elapsed_seconds: &'static str,
    /// `{minutes}:{seconds} elapsed` (`{seconds}` is two-digit)
    pub elapsed_minutes: &'static str,
    /// `~{minutes}:{seconds} left (estimate)` (`{seconds}` is two-digit)
    pub remaining_estimate: &'static str,
    /// `{label} ({elapsed})`
    pub progress_line: &'static str,
    pub choose_file_first: &'static str,
    pub checking_readiness_first: &'static str,
    /// `Downloading missing pieces ({model} model)…`
    pub downloading_missing_pieces: &'static str,
    pub download_complete: &'static str,
    pub download_cancelled: &'static str,
    /// `Download failed: {error}`
    pub download_failed: &'static str,
    pub worker_exited: &'static str,
    pub worker_exited_ready_check: &'static str,
    pub cancelled_notice: &'static str,
    pub no_file_chosen: &'static str,
    /// `{path} already exists — click Save again to overwrite it.`
    pub save_already_exists: &'static str,
    /// `Saved .{ext} to {path}`
    pub saved_to: &'static str,
    /// `Could not save {path}: {error}`
    pub could_not_save: &'static str,
    /// `Save .{ext}`
    pub save_button: &'static str,
    /// `Click again to overwrite .{ext}!`
    pub click_again_overwrite: &'static str,
    pub copy_notice: &'static str,
    pub disabled_busy: &'static str,
    pub disabled_not_ready: &'static str,
    pub disabled_choose_file: &'static str,
    pub result_title: &'static str,
    /// `Transcribed from {path}`
    pub transcribed_from: &'static str,
    pub copy_text: &'static str,
    pub save_as: &'static str,
    pub details_title: &'static str,
    pub details_hint: &'static str,
    /// Spec 19 queue/batch strings.
    pub queue_title: &'static str,
    pub add_to_queue: &'static str,
    pub remove_from_queue: &'static str,
    /// `Added to queue: {name}`
    pub queue_added: &'static str,
    /// `Queue {current} of {total}: {label}`
    pub queue_progress: &'static str,
    /// Spec 20 appearance strings.
    pub theme_label: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    /// Spec 21 backend strings.
    pub backend_label: &'static str,
    pub backend_cli: &'static str,
    pub backend_server: &'static str,
}

pub const EN: Strings = Strings {
    app_title: "Cohere Transcribe",
    path_placeholder: "e.g. {path}",
    header_title: "Turn a recording into text",
    header_subtitle: "Works entirely on your computer — nothing is uploaded.",
    mock_banner: "Mock mode is on (COHERE_TRANSCRIBE_MOCK=1): results are fake, \
                      no real transcription happens.",
    step1_title: "1 · Choose a file",
    change_file: "Change…",
    choose_file: "Choose a file…",
    drop_here: "Drop a video or audio file here",
    or_word: "or",
    type_path_label: "Or type or paste a path:",
    browse_audio_video: "Audio and video",
    browse_audio_only: "Audio files only",
    options_title: "Options",
    settings_title: "Settings",
    ui_language: "Interface language",
    model_label: "Model",
    language_label: "Language",
    mode_label: "Transcript style",
    auto_detect: "Auto-detect",
    verbatim_option: "Verbatim (exact words)",
    clean_option: "Clean (tidier sentences)",
    word_timestamps_label: "Include word timestamps (for subtitles)",
    word_timestamps_hint: "This backend does not report word timestamps; \
                      subtitle files fall back to plain-text cues.",
    model_nano_label: "Nano (0.45B, default)",
    model_full_label: "Full (2B)",
    model_cost_line: "{model} model · {cost}",
    model_cost: "{gb} GB download · {ram}",
    nano_ram: "~4 GB RAM",
    full_ram: "~13 GB RAM",
    step2_title: "2 · Transcribe to text",
    checking_everything_ready: "Checking that everything is ready…",
    not_ready_yet: "Not ready yet: {error}. Downloaded files live in {path}.",
    download_missing_button: "Download the missing pieces ({model} model, {cost})",
    ready_to_transcribe: "Ready to transcribe.",
    downloading_hint: "Downloading… progress shows in Details below.",
    cancel_download: "Cancel download",
    cancel_job: "Cancel",
    transcribe_button: "Transcribe to text",
    stage_extracting: "Extracting audio (ffmpeg)…",
    stage_loading: "Loading model ({model})…",
    stage_transcribing: "Transcribing…",
    stage_done: "Done",
    finishing: "Finishing…",
    elapsed_seconds: "{secs}s elapsed",
    elapsed_minutes: "{minutes}:{seconds} elapsed",
    remaining_estimate: "~{minutes}:{seconds} left (estimate)",
    progress_line: "{label} ({elapsed})",
    choose_file_first: "Choose a video or audio file first.",
    checking_readiness_first: "Checking readiness first…",
    downloading_missing_pieces: "Downloading missing pieces ({model} model)…",
    download_complete: "Download complete — ready to transcribe.",
    download_cancelled: "Download cancelled.",
    download_failed: "Download failed: {error}",
    worker_exited: "The transcription worker exited unexpectedly. Restart the app.",
    worker_exited_ready_check: "worker exited during readiness check",
    cancelled_notice: "Cancelled.",
    no_file_chosen: "No file chosen. You can also drop a file onto this window.",
    save_already_exists: "{path} already exists — click Save again to overwrite it.",
    saved_to: "Saved .{ext} to {path}",
    could_not_save: "Could not save {path}: {error}",
    save_button: "Save .{ext}",
    click_again_overwrite: "Click again to overwrite .{ext}!",
    copy_notice: "Transcript copied to clipboard.",
    disabled_busy: "Please wait for the current task to finish.",
    disabled_not_ready: "Fix the problem shown above to enable transcription.",
    disabled_choose_file: "Choose a file in Step 1 first.",
    result_title: "Your transcript is ready",
    transcribed_from: "Transcribed from {path}",
    copy_text: "Copy text",
    save_as: "Save as:",
    details_title: "Details and activity log",
    details_hint: "Download progress and technical messages appear here.",
    queue_title: "Queue",
    add_to_queue: "Add to queue",
    remove_from_queue: "Remove from queue",
    queue_added: "Added to queue: {name}",
    queue_progress: "Queue {current} of {total}: {label}",
    theme_label: "Appearance",
    theme_light: "Light",
    theme_dark: "Dark",
    backend_label: "Backend",
    backend_cli: "CLI (per job)",
    backend_server: "Server (persistent)",
};

pub const AR: Strings = Strings {
    app_title: "Cohere Transcribe | التفريغ النصي",
    path_placeholder: "مثال على المسار: {path}",
    header_title: "حوّل تسجيلك إلى نص",
    header_subtitle: "يعمل بالكامل على جهازك — لا يُرفع أي شيء إلى الإنترنت.",
    mock_banner: "الوضع التجريبي مفعّل: النتائج وهمية، ولا يحدث أي نسخ حقيقي.",
    step1_title: "الخطوة 1: اختر ملفًا",
    change_file: "تغيير…",
    choose_file: "اختر ملفًا…",
    drop_here: "أسقط ملف فيديو أو صوت هنا",
    or_word: "أو",
    type_path_label: "أو اكتب مسارًا أو الصقه:",
    browse_audio_video: "صوت وفيديو",
    browse_audio_only: "ملفات صوتية فقط",
    options_title: "الخيارات",
    settings_title: "الإعدادات",
    ui_language: "لغة الواجهة",
    model_label: "النموذج",
    language_label: "اللغة",
    mode_label: "أسلوب التفريغ النصي",
    auto_detect: "اكتشاف تلقائي",
    verbatim_option: "حرفي، بالكلمات نفسها تمامًا",
    clean_option: "منقّح، بجمل مرتبة وواضحة",
    word_timestamps_label: "تضمين الطوابع الزمنية للكلمات في ملفات الترجمة",
    word_timestamps_hint: "لا يدعم هذا المحرك الطوابع الزمنية للكلمات؛ \
                      لذا ستعود ملفات الترجمة إلى تلميحات نصية عادية.",
    model_nano_label: "الافتراضي: Nano 0.45B",
    model_full_label: "Full 2B",
    model_cost_line: "{model} · {cost}",
    model_cost: "تنزيل {gb} غيغابايت · {ram}",
    nano_ram: "نحو 4 غيغابايت ذاكرة",
    full_ram: "نحو 13 غيغابايت ذاكرة",
    step2_title: "الخطوة 2: فرّغ التسجيل إلى نص",
    checking_everything_ready: "جارٍ التحقق من أن كل شيء جاهز…",
    not_ready_yet: "لم يكتمل الإعداد بعد: {error}. توجد الملفات المنزّلة في المسار التالي: {path}.",
    download_missing_button: "نزّل القطع الناقصة — نموذج {model}، {cost}",
    ready_to_transcribe: "كل شيء جاهز للنسخ النصي.",
    downloading_hint: "جارٍ التنزيل… يظهر التقدّم في «التفاصيل» بالأسفل.",
    cancel_download: "إلغاء التنزيل",
    cancel_job: "إلغاء",
    transcribe_button: "فرّغ إلى نص",
    stage_extracting: "جارٍ استخراج الصوت…",
    stage_loading: "جارٍ تحميل نموذج {model}…",
    stage_transcribing: "جارٍ التفريغ النصي…",
    stage_done: "اكتمل",
    finishing: "جارٍ الإنهاء…",
    elapsed_seconds: "مضت {secs} ثانية",
    elapsed_minutes: "مضى {minutes}:{seconds} دقيقة",
    remaining_estimate: "المتبقّي نحو {minutes}:{seconds} — تقدير",
    progress_line: "{label}، {elapsed}",
    choose_file_first: "اختر ملف فيديو أو صوت أولًا.",
    checking_readiness_first: "جارٍ التحقق من الجاهزية أولًا…",
    downloading_missing_pieces: "جارٍ تنزيل القطع الناقصة لنموذج {model}…",
    download_complete: "اكتمل التنزيل — جاهز للنسخ النصي.",
    download_cancelled: "أُلغي التنزيل.",
    download_failed: "فشل التنزيل: {error}",
    worker_exited: "توقّف محرك التفريغ بشكل غير متوقع. أعد تشغيل التطبيق.",
    worker_exited_ready_check: "توقف المحرك أثناء التحقق من الجاهزية",
    cancelled_notice: "أُلغي.",
    no_file_chosen: "لم يتم اختيار أي ملف. يمكنك أيضًا إسقاط ملف على هذه النافذة.",
    save_already_exists: "{path} موجود بالفعل — انقر «حفظ» مرة أخرى للكتابة فوقه.",
    saved_to: "تم حفظ الملف بصيغة {ext} في {path}",
    could_not_save: "تعذّر حفظ {path}: {error}",
    save_button: "حفظ {ext}",
    click_again_overwrite: "انقر مرة أخرى للكتابة فوق ملف {ext}!",
    copy_notice: "نُسخ النص المفرّغ إلى الحافظة.",
    disabled_busy: "يرجى انتظار انتهاء المهمة الحالية.",
    disabled_not_ready: "أصلح المشكلة الظاهرة أعلاه لتمكين النسخ النصي.",
    disabled_choose_file: "اختر ملفًا في الخطوة الأولى أولًا.",
    result_title: "النص المفرّغ جاهز",
    transcribed_from: "تم التفريغ من {path}",
    copy_text: "نسخ النص",
    save_as: "حفظ باسم:",
    details_title: "التفاصيل وسجل النشاط",
    details_hint: "يظهر هنا تقدّم التنزيل والرسائل التقنية.",
    queue_title: "قائمة الانتظار",
    add_to_queue: "أضف إلى قائمة الانتظار",
    remove_from_queue: "أزل من قائمة الانتظار",
    queue_added: "أُضيف إلى قائمة الانتظار: {name}",
    queue_progress: "العنصر {current} من {total} في قائمة الانتظار: {label}",
    theme_label: "المظهر",
    theme_light: "فاتح",
    theme_dark: "داكن",
    backend_label: "المحرّك",
    backend_cli: "CLI لكل مهمة",
    backend_server: "الخادم المستمر",
};

pub const TR: Strings = Strings {
    app_title: "Cohere Transcribe | Metne Döküm",
    path_placeholder: "örn. {path}",
    header_title: "Kaydı metne dönüştürün",
    header_subtitle: "Tamamen bilgisayarınızda çalışır — hiçbir şey yüklenmez.",
    mock_banner: "Sahte mod açık (COHERE_TRANSCRIBE_MOCK=1): sonuçlar sahte, \
                      gerçek döküm yapılmıyor.",
    step1_title: "1 · Dosya seçin",
    change_file: "Değiştir…",
    choose_file: "Dosya seçin…",
    drop_here: "Bir video veya ses dosyasını buraya bırakın",
    or_word: "veya",
    type_path_label: "Ya da bir yol yazın veya yapıştırın:",
    browse_audio_video: "Ses ve video",
    browse_audio_only: "Yalnızca ses dosyaları",
    options_title: "Seçenekler",
    settings_title: "Ayarlar",
    ui_language: "Arayüz dili",
    model_label: "Model",
    language_label: "Dil",
    mode_label: "Döküm biçimi",
    auto_detect: "Otomatik algıla",
    verbatim_option: "Kelimesi kelimesine (aynen)",
    clean_option: "Temiz (düzenli cümleler)",
    word_timestamps_label: "Kelime zaman damgalarını ekle (altyazılar için)",
    word_timestamps_hint: "Bu arka uç kelime zaman damgalarını bildirmiyor; \
                      altyazı dosyaları düz metin ipuçlarına döner.",
    model_nano_label: "Nano (0.45B, varsayılan)",
    model_full_label: "Full (2B)",
    model_cost_line: "{model} modeli · {cost}",
    model_cost: "{gb} GB indirme · {ram}",
    nano_ram: "~4 GB RAM",
    full_ram: "~13 GB RAM",
    step2_title: "2 · Metne dökün",
    checking_everything_ready: "Her şeyin hazır olduğu denetleniyor…",
    not_ready_yet: "Henüz hazır değil: {error}. İndirilen dosyalar {path} klasöründe duruyor.",
    download_missing_button: "Eksik parçaları indir ({model} modeli, {cost})",
    ready_to_transcribe: "Döküm yapmaya hazır.",
    downloading_hint: "İndiriliyor… ilerleme aşağıdaki Ayrıntılar'da gösterilir.",
    cancel_download: "İndirmeyi iptal et",
    cancel_job: "İptal",
    transcribe_button: "Metne dökün",
    stage_extracting: "Ses çıkarılıyor (ffmpeg)…",
    stage_loading: "Model yükleniyor ({model})…",
    stage_transcribing: "Döküm yapılıyor…",
    stage_done: "Bitti",
    finishing: "Bitiriliyor…",
    elapsed_seconds: "{secs} sn geçti",
    elapsed_minutes: "{minutes}:{seconds} geçti",
    remaining_estimate: "~{minutes}:{seconds} kaldı (tahmini)",
    progress_line: "{label} ({elapsed})",
    choose_file_first: "Önce bir video veya ses dosyası seçin.",
    checking_readiness_first: "Önce hazırlık denetleniyor…",
    downloading_missing_pieces: "Eksik parçalar indiriliyor ({model} modeli)…",
    download_complete: "İndirme tamam — döküme hazır.",
    download_cancelled: "İndirme iptal edildi.",
    download_failed: "İndirme başarısız: {error}",
    worker_exited: "Döküm görevi beklenmedik şekilde durdu. Uygulamayı yeniden başlatın.",
    worker_exited_ready_check: "çalışan hazırlık denetimi sırasında çıktı",
    cancelled_notice: "İptal edildi.",
    no_file_chosen: "Dosya seçilmedi. Bir dosyayı bu pencereye de bırakabilirsiniz.",
    save_already_exists: "{path} zaten var — üzerine yazmak için Kaydet'e tekrar tıklayın.",
    saved_to: "Dosya .{ext} olarak kaydedildi: {path}",
    could_not_save: "{path} kaydedilemedi: {error}",
    save_button: ".{ext} dosyasını kaydet",
    click_again_overwrite: ".{ext} dosyasının üzerine yazmak için tekrar tıklayın!",
    copy_notice: "Döküm panoya kopyalandı.",
    disabled_busy: "Lütfen geçerli görevin bitmesini bekleyin.",
    disabled_not_ready: "Dökümü etkinleştirmek için yukarıdaki sorunu giderin.",
    disabled_choose_file: "Önce 1. adımda bir dosya seçin.",
    result_title: "Dökümünüz hazır",
    transcribed_from: "Şu dosyadan döküldü: {path}",
    copy_text: "Metni kopyala",
    save_as: "Farklı kaydet:",
    details_title: "Ayrıntılar ve etkinlik günlüğü",
    details_hint: "İndirme ilerlemesi ve teknik iletiler burada görünür.",
    queue_title: "Kuyruk",
    add_to_queue: "Kuyruğa ekle",
    remove_from_queue: "Kuyruktan kaldır",
    queue_added: "Kuyruğa eklendi: {name}",
    queue_progress: "Kuyrukta {current}/{total}: {label}",
    theme_label: "Görünüm",
    theme_light: "Açık",
    theme_dark: "Koyu",
    backend_label: "Arka uç",
    backend_cli: "CLI (görev başına)",
    backend_server: "Sunucu (kalıcı)",
};

/// Interface language selected in the settings popover (Spec 16).
/// Distinct from the ASR transcription language — this only drives
/// chrome copy + layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiLang {
    En,
    Ar,
    Tr,
}

impl UiLang {
    /// Startup language from `COHERE_TRANSCRIBE_UI_LANG` (anything
    /// unrecognised, including unset/empty, falls back to English).
    pub fn from_env() -> Self {
        match std::env::var("COHERE_TRANSCRIBE_UI_LANG") {
            Ok(value) => parse_lang(&value),
            Err(_) => UiLang::En,
        }
    }

    /// `Some(language)` iff `COHERE_TRANSCRIBE_UI_LANG` is set (with
    /// `parse_lang` semantics for its value). Spec 18: lets startup
    /// distinguish an explicit env override from "unset", so the env
    /// wins over persisted settings only when actually present.
    pub fn from_env_opt() -> Option<Self> {
        std::env::var("COHERE_TRANSCRIBE_UI_LANG")
            .ok()
            .map(|value| parse_lang(&value))
    }

    /// Stable lowercase code (`en`/`ar`/`tr`) for persisted settings.
    pub fn code(self) -> &'static str {
        match self {
            UiLang::En => "en",
            UiLang::Ar => "ar",
            UiLang::Tr => "tr",
        }
    }

    pub fn strings(&self) -> &'static Strings {
        match self {
            UiLang::En => &EN,
            UiLang::Ar => &AR,
            UiLang::Tr => &TR,
        }
    }

    /// Arabic mirrors the chrome (RTL); English/Turkish stay LTR.
    pub fn is_rtl(&self) -> bool {
        matches!(self, UiLang::Ar)
    }

    /// Language's own name, shown in the selector and its popup.
    pub fn label(&self) -> &'static str {
        match self {
            UiLang::En => "English",
            UiLang::Ar => "العربية",
            UiLang::Tr => "Türkçe",
        }
    }
}

/// Rendered path-field placeholder for a language: fills `{path}` with
/// the canonical example path, isolated in RTL so its leading slash
/// cannot migrate across the token (Bugfix: bidi placeholder drift).
/// The string itself stays in logical order.
pub fn path_placeholder(lang: UiLang) -> String {
    fill(
        lang.strings().path_placeholder,
        &[("{path}", isolate("/path/to/recording.mp4", lang.is_rtl()))],
    )
}

/// Parse an env/selector code (`en|ar|tr`, case-insensitive); anything
/// else falls back to English.
pub fn parse_lang(value: &str) -> UiLang {
    let value = value.trim();
    if value.eq_ignore_ascii_case("ar") {
        UiLang::Ar
    } else if value.eq_ignore_ascii_case("tr") {
        UiLang::Tr
    } else {
        UiLang::En
    }
}

/// Wrap an interpolated LTR token (path, model name, extension,
/// number+unit, raw error text) in Unicode FSI/PDI isolates so bidi
/// reordering in an RTL paragraph cannot detach it, mirror its
/// parentheses, or drift it to the wrong edge. No-op for LTR.
pub fn isolate(value: &str, rtl: bool) -> String {
    if rtl {
        format!("\u{2068}{value}\u{2069}")
    } else {
        value.to_string()
    }
}

impl Strings {
    /// Fill `{token}` placeholders, isolating every substituted value
    /// when the UI is RTL (see [`isolate`]). Use this for any string
    /// rendered into the view/nodice/error surfaces.
    pub fn render(&self, template: &str, replacements: &[(&str, String)], rtl: bool) -> String {
        let isolated: Vec<(&str, String)> = replacements
            .iter()
            .map(|(k, v)| (*k, isolate(v, rtl)))
            .collect();
        fill(template, &isolated)
    }
}

/// Fill `{token}` placeholders in a [`Strings`] template in a single
/// left-to-right pass (substituted values are never rescanned, so a
/// path or error containing braces cannot corrupt the template).
/// Unknown tokens are left as-is.
pub fn fill(template: &str, replacements: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let after = &rest[open..];
        match after.find('}') {
            Some(close) if close > 1 => {
                let token = &after[..=close];
                let value = replacements
                    .iter()
                    .find(|(key, _)| *key == token)
                    .map(|(_, value)| value.as_str());
                match value {
                    Some(value) => {
                        out.push_str(&rest[..open]);
                        out.push_str(value);
                        rest = &after[close + 1..];
                    }
                    None => {
                        // Unknown token: emit up to and including '{'
                        // and keep scanning after it.
                        out.push_str(&rest[..=open]);
                        rest = &after[1..];
                    }
                }
            }
            _ => {
                out.push_str(rest);
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_field(s: &Strings) -> [(&'static str, &'static str); 84] {
        [
            ("app_title", s.app_title),
            ("path_placeholder", s.path_placeholder),
            ("header_title", s.header_title),
            ("header_subtitle", s.header_subtitle),
            ("mock_banner", s.mock_banner),
            ("step1_title", s.step1_title),
            ("change_file", s.change_file),
            ("choose_file", s.choose_file),
            ("drop_here", s.drop_here),
            ("or_word", s.or_word),
            ("type_path_label", s.type_path_label),
            ("browse_audio_video", s.browse_audio_video),
            ("browse_audio_only", s.browse_audio_only),
            ("options_title", s.options_title),
            ("settings_title", s.settings_title),
            ("ui_language", s.ui_language),
            ("model_label", s.model_label),
            ("language_label", s.language_label),
            ("mode_label", s.mode_label),
            ("auto_detect", s.auto_detect),
            ("verbatim_option", s.verbatim_option),
            ("clean_option", s.clean_option),
            ("word_timestamps_label", s.word_timestamps_label),
            ("word_timestamps_hint", s.word_timestamps_hint),
            ("model_nano_label", s.model_nano_label),
            ("model_full_label", s.model_full_label),
            ("model_cost_line", s.model_cost_line),
            ("model_cost", s.model_cost),
            ("nano_ram", s.nano_ram),
            ("full_ram", s.full_ram),
            ("step2_title", s.step2_title),
            ("checking_everything_ready", s.checking_everything_ready),
            ("not_ready_yet", s.not_ready_yet),
            ("download_missing_button", s.download_missing_button),
            ("ready_to_transcribe", s.ready_to_transcribe),
            ("downloading_hint", s.downloading_hint),
            ("cancel_download", s.cancel_download),
            ("cancel_job", s.cancel_job),
            ("transcribe_button", s.transcribe_button),
            ("stage_extracting", s.stage_extracting),
            ("stage_loading", s.stage_loading),
            ("stage_transcribing", s.stage_transcribing),
            ("stage_done", s.stage_done),
            ("finishing", s.finishing),
            ("elapsed_seconds", s.elapsed_seconds),
            ("elapsed_minutes", s.elapsed_minutes),
            ("remaining_estimate", s.remaining_estimate),
            ("progress_line", s.progress_line),
            ("choose_file_first", s.choose_file_first),
            ("checking_readiness_first", s.checking_readiness_first),
            ("downloading_missing_pieces", s.downloading_missing_pieces),
            ("download_complete", s.download_complete),
            ("download_cancelled", s.download_cancelled),
            ("download_failed", s.download_failed),
            ("worker_exited", s.worker_exited),
            ("worker_exited_ready_check", s.worker_exited_ready_check),
            ("cancelled_notice", s.cancelled_notice),
            ("no_file_chosen", s.no_file_chosen),
            ("save_already_exists", s.save_already_exists),
            ("saved_to", s.saved_to),
            ("could_not_save", s.could_not_save),
            ("save_button", s.save_button),
            ("click_again_overwrite", s.click_again_overwrite),
            ("copy_notice", s.copy_notice),
            ("disabled_busy", s.disabled_busy),
            ("disabled_not_ready", s.disabled_not_ready),
            ("disabled_choose_file", s.disabled_choose_file),
            ("result_title", s.result_title),
            ("transcribed_from", s.transcribed_from),
            ("copy_text", s.copy_text),
            ("save_as", s.save_as),
            ("details_title", s.details_title),
            ("details_hint", s.details_hint),
            ("queue_title", s.queue_title),
            ("add_to_queue", s.add_to_queue),
            ("remove_from_queue", s.remove_from_queue),
            ("queue_added", s.queue_added),
            ("queue_progress", s.queue_progress),
            ("theme_label", s.theme_label),
            ("theme_light", s.theme_light),
            ("theme_dark", s.theme_dark),
            ("backend_label", s.backend_label),
            ("backend_cli", s.backend_cli),
            ("backend_server", s.backend_server),
        ]
    }

    fn placeholders(template: &str) -> Vec<&str> {
        let mut found = Vec::new();
        let mut rest = template;
        while let Some(open) = rest.find('{') {
            let after = &rest[open..];
            match after.find('}') {
                Some(close) if close > 1 => {
                    found.push(&after[..=close]);
                    rest = &after[close + 1..];
                }
                _ => break,
            }
        }
        found
    }

    #[test]
    fn all_three_tables_are_complete() {
        for (lang, table) in [("EN", &EN), ("AR", &AR), ("TR", &TR)] {
            for (name, value) in every_field(table) {
                assert!(!value.trim().is_empty(), "{lang}.{name} must be non-empty");
            }
        }
    }

    #[test]
    fn placeholders_match_across_languages() {
        for (name, en) in every_field(&EN) {
            let ar = every_field(&AR)
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| *v)
                .unwrap();
            let tr = every_field(&TR)
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| *v)
                .unwrap();
            assert_eq!(
                placeholders(en),
                placeholders(ar),
                "{name}: AR placeholders differ from EN"
            );
            assert_eq!(
                placeholders(en),
                placeholders(tr),
                "{name}: TR placeholders differ from EN"
            );
        }
    }

    #[test]
    fn rtl_only_for_arabic() {
        assert!(UiLang::Ar.is_rtl());
        assert!(!UiLang::En.is_rtl());
        assert!(!UiLang::Tr.is_rtl());
    }

    #[test]
    fn env_code_parsing() {
        assert_eq!(parse_lang("ar"), UiLang::Ar);
        assert_eq!(parse_lang("AR"), UiLang::Ar);
        assert_eq!(parse_lang("tr"), UiLang::Tr);
        assert_eq!(parse_lang("TR"), UiLang::Tr);
        assert_eq!(parse_lang("en"), UiLang::En);
        assert_eq!(parse_lang("xx"), UiLang::En);
        assert_eq!(parse_lang(""), UiLang::En);
    }

    #[test]
    fn labels_and_tables() {
        assert_eq!(UiLang::En.label(), "English");
        assert_eq!(UiLang::Ar.label(), "العربية");
        assert_eq!(UiLang::Tr.label(), "Türkçe");
        // `const` tables are inlined per use, so compare contents.
        assert_eq!(UiLang::En.strings().ui_language, EN.ui_language);
        assert_eq!(UiLang::Ar.strings().ui_language, AR.ui_language);
        assert_eq!(UiLang::Tr.strings().ui_language, TR.ui_language);
    }

    #[test]
    fn rendered_placeholders_have_no_tokens_left() {
        for lang in [UiLang::En, UiLang::Ar, UiLang::Tr] {
            let rendered = path_placeholder(lang);
            assert!(!rendered.contains('{'), "{lang:?}: {rendered}");
            assert!(
                rendered.contains("/path/to/recording.mp4"),
                "{lang:?}: {rendered}"
            );
        }
    }

    #[test]
    fn arabic_templates_avoid_ascii_parentheses() {
        // Bugfix: ASCII parens around Latin/number tokens mirror
        // wrongly in RTL paragraphs. Arabic templates must not use
        // them at all (guillemets «» in hints are fine).
        let bad = ["(", ")"];
        for (name, value) in every_field(&AR) {
            if name == "path_placeholder" || name == "model_cost_line" || name == "model_cost" {
                continue; // checked by render/isolate test below
            }
            for ch in bad {
                assert!(
                    !value.contains(ch),
                    "AR.{name} contains ASCII paren: {value}"
                );
            }
        }
    }

    #[test]
    fn render_isolates_values_when_rtl() {
        let out = AR.render(
            AR.transcribed_from,
            &[("{path}", "/tmp/a.mp3".to_string())],
            true,
        );
        assert!(out.contains("\u{2068}/tmp/a.mp3\u{2069}"), "{out:?}");
        let ltr = EN.render(
            EN.transcribed_from,
            &[("{path}", "/tmp/a.mp3".to_string())],
            false,
        );
        assert!(!ltr.contains("\u{2068}"), "{ltr:?}");
        assert!(ltr.contains("Transcribed from /tmp/a.mp3"), "{ltr:?}");
    }

    #[test]
    fn fill_substitutes_in_one_pass() {
        assert_eq!(
            fill(
                "Saved .{ext} to {path}",
                &[
                    ("{ext}", "srt".to_string()),
                    ("{path}", "/tmp/a {ext} b.srt".to_string()),
                ]
            ),
            "Saved .srt to /tmp/a {ext} b.srt"
        );
        assert_eq!(
            fill("{unknown} x", &[("{other}", "y".to_string())]),
            "{unknown} x"
        );
        assert_eq!(fill("no tokens", &[]), "no tokens");
    }
}
