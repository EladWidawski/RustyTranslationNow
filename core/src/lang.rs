//! Languages: own name, English and Hebrew names (for search), flag, and which engines speak them.
use serde::Serialize;

#[derive(Serialize, Clone, Copy)]
pub struct Lang {
    pub code: &'static str,
    pub native: &'static str,
    pub en: &'static str,
    pub he: &'static str,
    /// File name in ui/flags. A flag is only a visual hint; many languages span countries.
    pub flag: &'static str,
}

macro_rules! langs { ($($c:literal $n:literal $e:literal $h:literal $f:literal)*) => {
    pub const LANGS: &[Lang] = &[$(Lang { code: $c, native: $n, en: $e, he: $h, flag: $f }),*];
} }

langs! {
    "he" "עברית" "Hebrew" "עברית" "il"
    "en" "English" "English" "אנגלית" "gb"
    "es" "Español" "Spanish" "ספרדית" "es"
    "fr" "Français" "French" "צרפתית" "fr"
    "de" "Deutsch" "German" "גרמנית" "de"
    "ru" "Русский" "Russian" "רוסית" "ru"
    "ar" "العربية" "Arabic" "ערבית" "sa"
    "pt-BR" "Português (Brasil)" "Portuguese (Brazil)" "פורטוגזית ברזיל" "br"
    "it" "Italiano" "Italian" "איטלקית" "it"
    "ja" "日本語" "Japanese" "יפנית" "jp"
    "ko" "한국어" "Korean" "קוריאנית" "kr"
    "zh-Hans" "简体中文" "Chinese (Simplified)" "סינית מפושטת" "cn"
    "tr" "Türkçe" "Turkish" "טורקית" "tr"
    "uk" "Українська" "Ukrainian" "אוקראינית" "ua"
    "pl" "Polski" "Polish" "פולנית" "pl"
    "nl" "Nederlands" "Dutch" "הולנדית" "nl"
    "hi" "हिन्दी" "Hindi" "הינדי" "in"
    "af" "Afrikaans" "Afrikaans" "אפריקאנס" "za"
    "ak" "Akan" "Akan" "אקאן" "gh"
    "sq" "Shqip" "Albanian" "אלבנית" "al"
    "am" "አማርኛ" "Amharic" "אמהרית" "et"
    "hy" "Հայերեն" "Armenian" "ארמנית" "am"
    "az" "Azərbaycanca" "Azerbaijani" "אזרית" "az"
    "eu" "Euskara" "Basque" "בסקית" "es-pv"
    "be" "Беларуская" "Belarusian" "בלארוסית" "by"
    "bn" "বাংলা" "Bengali" "בנגלית" "bd"
    "bg" "Български" "Bulgarian" "בולגרית" "bg"
    "my" "မြန်မာ" "Burmese" "בורמזית" "mm"
    "ca" "Català" "Catalan" "קטלאנית" "es-ct"
    "zh-Hant" "繁體中文" "Chinese (Traditional)" "סינית מסורתית" "tw"
    "hr" "Hrvatski" "Croatian" "קרואטית" "hr"
    "cs" "Čeština" "Czech" "צ'כית" "cz"
    "da" "Dansk" "Danish" "דנית" "dk"
    "et" "Eesti" "Estonian" "אסטונית" "ee"
    "fil" "Filipino" "Filipino" "פיליפינית" "ph"
    "fi" "Suomi" "Finnish" "פינית" "fi"
    "gl" "Galego" "Galician" "גליסית" "es-ga"
    "ka" "ქართული" "Georgian" "גאורגית" "ge"
    "el" "Ελληνικά" "Greek" "יוונית" "gr"
    "gu" "ગુજરાતી" "Gujarati" "גוג'ראטית" "in"
    "ha" "Hausa" "Hausa" "האוסה" "ng"
    "hu" "Magyar" "Hungarian" "הונגרית" "hu"
    "is" "Íslenska" "Icelandic" "איסלנדית" "is"
    "id" "Bahasa Indonesia" "Indonesian" "אינדונזית" "id"
    "jv" "Basa Jawa" "Javanese" "ג'אווה" "id"
    "kn" "ಕನ್ನಡ" "Kannada" "קנאדה" "in"
    "kk" "Қазақша" "Kazakh" "קזחית" "kz"
    "km" "ខ្មែរ" "Khmer" "חמרית" "kh"
    "rw" "Ikinyarwanda" "Kinyarwanda" "קיניארואנדה" "rw"
    "lo" "ລາວ" "Lao" "לאו" "la"
    "lv" "Latviešu" "Latvian" "לטבית" "lv"
    "lt" "Lietuvių" "Lithuanian" "ליטאית" "lt"
    "mk" "Македонски" "Macedonian" "מקדונית" "mk"
    "ms" "Bahasa Melayu" "Malay" "מלאית" "my"
    "ml" "മലയാളം" "Malayalam" "מלאיאלאם" "in"
    "mr" "मराठी" "Marathi" "מראטהי" "in"
    "mn" "Монгол" "Mongolian" "מונגולית" "mn"
    "ne" "नेपाली" "Nepali" "נפאלית" "np"
    "no" "Norsk" "Norwegian" "נורווגית" "no"
    "fa" "فارسی" "Persian" "פרסית" "ir"
    "pt-PT" "Português (Portugal)" "Portuguese (Portugal)" "פורטוגזית פורטוגל" "pt"
    "pa" "ਪੰਜਾਬੀ" "Punjabi" "פנג'אבית" "in"
    "ro" "Română" "Romanian" "רומנית" "ro"
    "sr" "Српски" "Serbian" "סרבית" "rs"
    "sd" "سنڌي" "Sindhi" "סינדהי" "pk"
    "si" "සිංහල" "Sinhala" "סינהלית" "lk"
    "sk" "Slovenčina" "Slovak" "סלובקית" "sk"
    "sl" "Slovenščina" "Slovenian" "סלובנית" "si"
    "su" "Basa Sunda" "Sundanese" "סונדנית" "id"
    "sw" "Kiswahili" "Swahili" "סוואהילי" "ke"
    "sv" "Svenska" "Swedish" "שוודית" "se"
    "ta" "தமிழ்" "Tamil" "טמילית" "in"
    "te" "తెలుగు" "Telugu" "טלוגו" "in"
    "th" "ไทย" "Thai" "תאית" "th"
    "ur" "اردو" "Urdu" "אורדו" "pk"
    "uz" "Oʻzbekcha" "Uzbek" "אוזבקית" "uz"
    "vi" "Tiếng Việt" "Vietnamese" "וייטנאמית" "vn"
    "zu" "isiZulu" "Zulu" "זולו" "za"
}

pub const ENGINES: [&str; 4] = ["gemini", "openai", "palabra", "local"];

/// The code an engine uses to speak a language, or None when it cannot.
pub fn target_code(engine: &str, code: &str) -> Option<&'static str> {
    let lang = LANGS.iter().find(|l| l.code == code)?;
    match engine {
        "gemini" => Some(lang.code),
        "openai" => Some(match code {
            "en" => "en", "es" => "es", "pt-BR" | "pt-PT" => "pt", "fr" => "fr", "ja" => "ja",
            "ru" => "ru", "zh-Hans" => "zh", "de" => "de", "ko" => "ko", "hi" => "hi",
            "id" => "id", "vi" => "vi", "it" => "it",
            _ => return None,
        }),
        "palabra" => Some(match code {
            "en" => "en-us", "pt-BR" => "pt-br", "pt-PT" => "pt", "zh-Hans" => "zh", "vi" => "vn",
            "he" | "ar" | "az" | "bg" | "cs" | "da" | "de" | "el" | "es" | "fil" | "fi" | "fr"
            | "hi" | "hr" | "hu" | "id" | "it" | "ja" | "ko" | "ms" | "nl" | "no" | "pl" | "ro"
            | "ru" | "sk" | "sv" | "ta" | "tr" | "uk" => lang.code,
            _ => return None,
        }),
        "local" => match code {
            "ar" | "da" | "de" | "el" | "en" | "es" | "fi" | "fr" | "he" | "hi" | "it" | "ja"
            | "ko" | "ms" | "nl" | "no" | "pl" | "pt-BR" | "pt-PT" | "ru" | "sv" | "sw" | "tr"
            | "uk" | "zh-Hans" | "zh-Hant" => Some(lang.code),
            _ => None,
        },
        _ => None,
    }
}

/// The code Palabra uses for the language being spoken.
pub fn palabra_source(code: &str) -> &'static str {
    match code {
        "en" => "en", "pt-BR" | "pt-PT" => "pt", "zh-Hans" | "zh-Hant" => "zh",
        "ar" => "ar", "cs" => "cs", "da" => "da", "nl" => "nl", "fi" => "fi", "fr" => "fr",
        "de" => "de", "el" => "el", "he" => "he", "hi" => "hi", "hu" => "hu", "it" => "it",
        "ja" => "ja", "ko" => "ko", "pl" => "pl", "ru" => "ru", "es" => "es", "tr" => "tr",
        "uk" => "uk",
        _ => "auto",
    }
}
