//! M52 (DATA_MODEL.md 12.5b): the third wave of commands that work without the model. As in `quick.rs`, every argument
//! is a value of a fixed list (or a checked number), and what happens on the PC is decided here. `win` is the thin layer
//! over Win32; the rest are pure functions with tests.
//!
//! What was there already and is not repeated here: time, date, battery, processor, memory and the current song
//! (`status`), light and dark theme (`system_theme`), minimize and maximize (`window`), winding, shuffle and repeat
//! (`media`), sleep (`system`).

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::quick::answer;
use super::tools::VolumeOp;
use crate::assistant::Local;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopOp {
    New,
    Next,
    Prev,
    Close,
    TaskView,
}

impl DesktopOp {
    pub fn parse(s: &str) -> Option<DesktopOp> {
        Some(match s {
            "new" => DesktopOp::New,
            "next" => DesktopOp::Next,
            "prev" => DesktopOp::Prev,
            "close" => DesktopOp::Close,
            "task_view" => DesktopOp::TaskView,
            _ => return None,
        })
    }

    pub fn keys(self) -> &'static [&'static str] {
        match self {
            DesktopOp::New => &["win", "ctrl", "d"],
            DesktopOp::Next => &["win", "ctrl", "right"],
            DesktopOp::Prev => &["win", "ctrl", "left"],
            DesktopOp::Close => &["win", "ctrl", "f4"],
            DesktopOp::TaskView => &["win", "tab"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Info {
    Weekday,
    Uptime,
    IpLocal,
    WifiName,
    AppVersion,
    /// `None`: the drive of Windows.
    DiskFree(Option<char>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioOp {
    WifiOn,
    WifiOff,
    BluetoothOn,
    BluetoothOff,
}

const RADIO_OPS: &[&str] = &["wifi_on", "wifi_off", "bluetooth_on", "bluetooth_off"];

impl RadioOp {
    pub fn parse(s: &str) -> Option<RadioOp> {
        Some(match s {
            "wifi_on" => RadioOp::WifiOn,
            "wifi_off" => RadioOp::WifiOff,
            "bluetooth_on" => RadioOp::BluetoothOn,
            "bluetooth_off" => RadioOp::BluetoothOff,
            _ => return None,
        })
    }

    pub fn wifi(self) -> bool {
        matches!(self, RadioOp::WifiOn | RadioOp::WifiOff)
    }

    pub fn on(self) -> bool {
        matches!(self, RadioOp::WifiOn | RadioOp::BluetoothOn)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlarmOp {
    At { hour: u32, minute: u32, label: Option<String> },
    List,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopwatchOp {
    Start,
    Stop,
    Lap,
    Reset,
}

const STOPWATCH_OPS: &[&str] = &["start", "stop", "lap", "reset"];

impl StopwatchOp {
    pub fn parse(s: &str) -> Option<StopwatchOp> {
        Some(match s {
            "start" => StopwatchOp::Start,
            "stop" => StopwatchOp::Stop,
            "lap" => StopwatchOp::Lap,
            "reset" => StopwatchOp::Reset,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chance {
    Coin,
    Dice,
    Number(u32),
}

pub const MIN_RANDOM: u32 = 2;
pub const MAX_RANDOM: u32 = 1_000_000;

/// One M52 command after its checks.
#[derive(Debug, Clone, PartialEq)]
pub enum Extra {
    Desktop(DesktopOp),
    Info(Info),
    AudioList,
    /// Windows has no public way to change the output (`IPolicyConfig` is not used): the sound settings open.
    AudioOutput,
    /// The volume of one program; `program` comes from the list of this PC.
    AppVolume { name: String, program: String, op: VolumeOp },
    Radio(RadioOp),
    Alarm(AlarmOp),
    Stopwatch(StopwatchOp),
    Convert { value: f64, from: &'static str, to: &'static str },
    Chance(Chance),
    /// `open_system` `drive`: only a drive that is there.
    Drive(char),
}

impl Extra {
    /// The tool and the arguments a set of phrases names it with.
    pub fn raw(&self) -> (&'static str, serde_json::Value) {
        use serde_json::json;
        match self {
            Extra::Desktop(op) => ("desktop", json!({ "op": match op { DesktopOp::New => "new", DesktopOp::Next => "next", DesktopOp::Prev => "prev", DesktopOp::Close => "close", DesktopOp::TaskView => "task_view" } })),
            Extra::Info(i) => ("info", match i {
                Info::Weekday => json!({ "op": "weekday" }),
                Info::Uptime => json!({ "op": "uptime" }),
                Info::IpLocal => json!({ "op": "ip_local" }),
                Info::WifiName => json!({ "op": "wifi_name" }),
                Info::AppVersion => json!({ "op": "app_version" }),
                Info::DiskFree(None) => json!({ "op": "disk_free" }),
                Info::DiskFree(Some(d)) => json!({ "op": "disk_free", "drive": d.to_string() }),
            }),
            Extra::AudioList => ("audio_device", json!({ "op": "list" })),
            Extra::AudioOutput => ("audio_device", json!({ "op": "output" })),
            Extra::AppVolume { name, op, .. } => ("app_volume", match op {
                VolumeOp::Set(v) => json!({ "name": name, "op": "set", "value": v }),
                VolumeOp::Up => json!({ "name": name, "op": "up" }),
                VolumeOp::Down => json!({ "name": name, "op": "down" }),
                VolumeOp::Mute => json!({ "name": name, "op": "mute" }),
            }),
            Extra::Radio(op) => ("radio", json!({ "op": RADIO_OPS[match op { RadioOp::WifiOn => 0, RadioOp::WifiOff => 1, RadioOp::BluetoothOn => 2, RadioOp::BluetoothOff => 3 }] })),
            Extra::Alarm(AlarmOp::At { hour, minute, label }) => ("alarm", match label {
                Some(l) => json!({ "at": format!("{hour:02}:{minute:02}"), "label": l }),
                None => json!({ "at": format!("{hour:02}:{minute:02}") }),
            }),
            Extra::Alarm(AlarmOp::List) => ("alarm", json!({ "op": "list" })),
            Extra::Alarm(AlarmOp::Cancel) => ("alarm", json!({ "op": "cancel" })),
            Extra::Stopwatch(op) => ("stopwatch", json!({ "op": STOPWATCH_OPS[match op { StopwatchOp::Start => 0, StopwatchOp::Stop => 1, StopwatchOp::Lap => 2, StopwatchOp::Reset => 3 }] })),
            Extra::Convert { value, from, to } => ("convert", json!({ "value": value, "from": from, "to": to })),
            Extra::Chance(Chance::Coin) => ("random", json!({ "op": "coin" })),
            Extra::Chance(Chance::Dice) => ("random", json!({ "op": "dice" })),
            Extra::Chance(Chance::Number(max)) => ("random", json!({ "op": "number", "max": max })),
            Extra::Drive(l) => ("open_system", json!({ "target": "drive", "letter": l.to_string() })),
        }
    }

    /// The name of the command in the phrase sets: the tool and its value.
    pub fn label(&self) -> String {
        let (tool, args) = self.raw();
        let value = args.get("op").or_else(|| args.get("target")).or_else(|| args.get("at")).or_else(|| args.get("to")).and_then(serde_json::Value::as_str).unwrap_or_default();
        format!("{tool}:{value}")
    }
}

// ---- Drives -----------------------------------------------------------------------------------------------------

/// A drive letter as it is said or written: Latin, or the Cyrillic letter that sounds like it.
pub fn drive_letter(said: &str) -> Option<char> {
    let said = said.trim().trim_end_matches(':').to_lowercase();
    let mut chars = said.chars();
    let one = chars.next()?;
    if chars.next().is_some() {
        return match said.as_str() {
            "цэ" | "це" | "си" => Some('C'),
            "дэ" | "де" | "ди" => Some('D'),
            "эф" => Some('F'),
            _ => None,
        };
    }
    match one {
        'a'..='z' => Some(one.to_ascii_uppercase()),
        'с' | 'ц' => Some('C'),
        'д' => Some('D'),
        'е' => Some('E'),
        'ф' => Some('F'),
        _ => None,
    }
}

// ---- Units ------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Length,
    Mass,
    Temperature,
    Volume,
    Speed,
    Area,
    Time,
    Data,
}

pub struct Unit {
    pub id: &'static str,
    pub kind: Kind,
    /// How many base units one is (temperature has its own formulas).
    factor: f64,
    /// The words for it in the 11 languages, as they are said (lower case).
    words: &'static str,
}

macro_rules! unit {
    ($id:literal, $kind:ident, $factor:expr, $words:literal) => {
        Unit { id: $id, kind: Kind::$kind, factor: $factor, words: $words }
    };
}

/// The words are separated by `|`. A new word goes to the unit it means in any language.
pub static UNITS: &[Unit] = &[
    unit!("mm", Length, 0.001, "mm|millimeter|millimeters|millimetre|millimetres|миллиметр|миллиметра|миллиметров|миллиметры|миллиметрах|milímetro|milímetros|millimètre|millimètres|milimetro|milimetros|毫米|ミリ|ミリメートル|मिलीमीटर|مليمتر|ملليمتر|миллиметрге|мм"),
    unit!("cm", Length, 0.01, "cm|centimeter|centimeters|centimetre|centimetres|сантиметр|сантиметра|сантиметров|сантиметры|сантиметрах|centímetro|centímetros|centimètre|centimètres|zentimeter|厘米|公分|センチ|センチメートル|सेंटीमीटर|سنتيمتر|سم|сантиметрге|см"),
    unit!("m", Length, 1.0, "m|meter|meters|metre|metres|метр|метра|метров|метры|метрах|metro|metros|mètre|mètres|米|公尺|メートル|मीटर|متر|أمتار|метрге|м"),
    unit!("km", Length, 1000.0, "km|kilometer|kilometers|kilometre|kilometres|километр|километра|километров|километры|километрах|kilómetro|kilómetros|kilomètre|kilomètres|quilômetro|quilômetros|quilómetros|公里|千米|キロ|キロメートル|किलोमीटर|كيلومتر|كيلومترات|километрге|км"),
    unit!("in", Length, 0.0254, "inch|inches|дюйм|дюйма|дюймов|дюймы|дюймах|pulgada|pulgadas|pouce|pouces|zoll|polegada|polegadas|英寸|インチ|इंच|بوصة|بوصات|дюймге"),
    unit!("ft", Length, 0.3048, "ft|foot|feet|фут|фута|футов|футы|футах|pie|pies|pied|pieds|fuß|fuss|pé|pés|英尺|フィート|फुट|फ़ुट|قدم|أقدام|футқа"),
    unit!("yd", Length, 0.9144, "yard|yards|ярд|ярда|ярдов|ярды|ярдах|yarda|yardas|jarda|jardas|码|ヤード|गज|ياردة|ярдқа"),
    unit!("mi", Length, 1609.344, "mile|miles|миля|мили|миль|милю|милях|milla|millas|meile|meilen|milha|milhas|mille|英里|マイル|मील|ميل|أميال|мильге|миляға"),
    unit!("mg", Mass, 0.000_001, "mg|milligram|milligrams|миллиграмм|миллиграмма|миллиграммов|miligramo|miligramos|milligramme|milligrammes|milligramm|miligrama|miligramas|毫克|ミリグラム|मिलीग्राम|مليغرام|миллиграмға|мг"),
    unit!("g", Mass, 0.001, "g|gram|grams|gramme|grammes|грамм|грамма|граммов|граммы|граммах|gramo|gramos|gramm|grama|gramas|克|グラム|ग्राम|غرام|جرام|граммға|г"),
    unit!("kg", Mass, 1.0, "kg|kilo|kilos|kilogram|kilograms|килограмм|килограмма|килограммов|килограммы|килограммах|кило|kilogramo|kilogramos|kilogramme|kilogrammes|kilogramm|quilo|quilos|quilograma|quilogramas|公斤|千克|キログラム|किलो|किलोग्राम|كيلوغرام|كيلو|килограмға|келіге|келі|кг"),
    unit!("t", Mass, 1000.0, "ton|tons|tonne|tonnes|тонна|тонны|тонн|тонну|тоннах|tonelada|toneladas|tonnen|吨|トン|टन|طن|тоннаға"),
    unit!("oz", Mass, 0.028_349_523_125, "oz|ounce|ounces|унция|унции|унций|унцию|унциях|onza|onzas|once|onces|unze|unzen|onça|onças|盎司|オンス|औंस|أونصة|унцияға"),
    unit!("lb", Mass, 0.453_592_37, "lb|lbs|pound|pounds|фунт|фунта|фунтов|фунты|фунтах|libra|libras|livre|livres|pfund|磅|ポンド|पाउंड|رطل|أرطال|фунтқа"),
    unit!("c", Temperature, 1.0, "c|celsius|degrees celsius|degrees c|цельсия|цельсий|градусов цельсия|градуса цельсия|градус цельсия|градусах цельсия|grados celsius|grados centígrados|degrés celsius|grad celsius|graus celsius|摄氏度|摄氏|摂氏|摂氏度|सेल्सियस|डिग्री सेल्सियस|مئوية|درجة مئوية|цельсий градус|цельсийге"),
    unit!("f", Temperature, 1.0, "f|fahrenheit|degrees fahrenheit|degrees f|фаренгейта|фаренгейт|по фаренгейту|градусов фаренгейта|градуса фаренгейта|градусах фаренгейта|grados fahrenheit|degrés fahrenheit|grad fahrenheit|graus fahrenheit|华氏度|华氏|華氏|華氏度|फ़ारेनहाइट|फारेनहाइट|डिग्री फ़ारेनहाइट|فهرنهايت|درجة فهرنهايت|фаренгейтке"),
    unit!("k", Temperature, 1.0, "kelvin|kelvins|кельвин|кельвина|кельвинов|кельвинах|开尔文|ケルビン|केल्विन|كلفن|кельвинге"),
    unit!("ml", Volume, 0.001, "ml|milliliter|milliliters|millilitre|millilitres|миллилитр|миллилитра|миллилитров|миллилитры|mililitro|mililitros|毫升|ミリリットル|मिलीलीटर|مليلتر|миллилитрге|мл"),
    unit!("l", Volume, 1.0, "l|liter|liters|litre|litres|литр|литра|литров|литры|литрах|litro|litros|升|リットル|लीटर|لتر|لترات|литрге|л"),
    unit!("gal", Volume, 3.785_411_784, "gallon|gallons|галлон|галлона|галлонов|галлоны|галлонах|galón|galones|gallone|gallonen|galão|galões|加仑|ガロン|गैलन|غالون|галлонға"),
    unit!("cup", Volume, 0.236_588_236_5, "cup|cups|чашка|чашки|чашек|taza|tazas|tasse|tasses|tassen|xícara|xícaras|量杯|カップ|कप|كوب|أكواب|кесеге"),
    unit!("kmh", Speed, 1.0 / 3.6, "kmh|km h|kilometers per hour|kilometres per hour|километров в час|километра в час|километры в час|км ч|kilómetros por hora|kilomètres par heure|stundenkilometer|kilometer pro stunde|quilômetros por hora|公里每小时|时速公里|キロ毎時|किलोमीटर प्रति घंटा|كيلومتر في الساعة|километр сағатына"),
    unit!("mph", Speed, 0.447_04, "mph|miles per hour|миль в час|мили в час|millas por hora|miles par heure|meilen pro stunde|milhas por hora|英里每小时|マイル毎時|मील प्रति घंटा|ميل في الساعة|миль сағатына"),
    unit!("ms", Speed, 1.0, "meters per second|metres per second|метров в секунду|метра в секунду|metros por segundo|mètres par seconde|meter pro sekunde|米每秒|メートル毎秒|मीटर प्रति सेकंड|متر في الثانية|метр секундына"),
    unit!("kn", Speed, 1852.0 / 3600.0, "knot|knots|узел|узла|узлов|узлы|nudo|nudos|nœud|nœuds|knoten|nós|节|ノット|नॉट|عقدة|түйінге"),
    unit!("m2", Area, 1.0, "square meter|square meters|square metre|square metres|квадратный метр|квадратных метра|квадратных метров|квадратные метры|metros cuadrados|mètres carrés|quadratmeter|metros quadrados|平方米|平米|平方メートル|वर्ग मीटर|متر مربع|шаршы метр"),
    unit!("km2", Area, 1_000_000.0, "square kilometer|square kilometers|square kilometres|квадратный километр|квадратных километра|квадратных километров|квадратные километры|kilómetros cuadrados|kilomètres carrés|quadratkilometer|quilômetros quadrados|平方公里|平方キロメートル|वर्ग किलोमीटर|كيلومتر مربع|шаршы километр"),
    unit!("ha", Area, 10_000.0, "hectare|hectares|гектар|гектара|гектаров|гектары|гектарах|hectárea|hectáreas|hektar|hectare|hectares|公顷|ヘクタール|हेक्टेयर|هكتار|гектарға"),
    unit!("acre", Area, 4_046.856_422_4, "acre|acres|акр|акра|акров|акры|акрах|morgen|英亩|エーカー|एकड़|فدان|акрға"),
    unit!("ft2", Area, 0.092_903_04, "square foot|square feet|квадратный фут|квадратных фута|квадратных футов|квадратные футы|pies cuadrados|pieds carrés|quadratfuß|pés quadrados|平方英尺|平方フィート|वर्ग फुट|قدم مربع|шаршы фут"),
    unit!("s", Time, 1.0, "second|seconds|секунда|секунды|секунд|секунду|секундах|segundo|segundos|seconde|secondes|sekunde|sekunden|秒|सेकंड|ثانية|ثواني|секундқа"),
    unit!("min", Time, 60.0, "minute|minutes|минута|минуты|минут|минуту|минутах|minuto|minutos|minuten|分钟|分|मिनट|دقيقة|دقائق|минутқа"),
    unit!("h", Time, 3600.0, "hour|hours|час|часа|часов|часы|часах|hora|horas|heure|heures|stunde|stunden|小时|時間|घंटा|घंटे|ساعة|ساعات|сағатқа|сағат|ч"),
    unit!("day", Time, 86_400.0, "day|days|день|дня|дней|дни|днях|сутки|суток|día|días|jour|jours|tag|tage|tagen|dia|dias|天|日|दिन|يوم|أيام|күнге|күн"),
    unit!("week", Time, 604_800.0, "week|weeks|неделя|недели|недель|неделю|неделях|semana|semanas|semaine|semaines|woche|wochen|周|星期|週間|हफ्ते|सप्ताह|أسبوع|أسابيع|аптаға|апта"),
    unit!("b", Data, 1.0, "byte|bytes|байт|байта|байтов|байты|octet|octets|字节|バイト|बाइट|بايت|байтқа"),
    unit!("kb", Data, 1024.0, "kb|kilobyte|kilobytes|килобайт|килобайта|килобайтов|килобайты|кб|kilooctet|kilooctets|千字节|キロバイト|किलोबाइट|كيلوبايت|килобайтқа"),
    unit!("mb", Data, 1_048_576.0, "mb|megabyte|megabytes|мегабайт|мегабайта|мегабайтов|мегабайты|мб|megaoctet|megaoctets|mégaoctets|兆字节|兆|メガバイト|मेगाबाइट|ميغابايت|ميجابايت|мегабайтқа"),
    unit!("gb", Data, 1_073_741_824.0, "gb|gigabyte|gigabytes|гигабайт|гигабайта|гигабайтов|гигабайты|гб|gigaoctet|gigaoctets|吉字节|ギガバイト|ギガ|गीगाबाइट|जीबी|غيغابايت|جيجابايت|гигабайтқа"),
    unit!("tb", Data, 1_099_511_627_776.0, "tb|terabyte|terabytes|терабайт|терабайта|терабайтов|терабайты|тб|teraoctet|teraoctets|太字节|テラバイト|テラ|टेराबाइट|تيرابايت|терабайтқа"),
];

fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric() || super::matcher::is_mark(*c)).flat_map(char::to_lowercase).collect()
}

/// A unit by its id or by the word that was said.
pub fn unit(said: &str) -> Option<&'static Unit> {
    let said = squash(said);
    UNITS.iter().find(|u| u.id == said).or_else(|| UNITS.iter().find(|u| u.words.split('|').any(|w| squash(w) == said)))
}

/// `value` of `from` in `to`; `None` for units of different kinds.
pub fn convert(value: f64, from: &str, to: &str) -> Option<f64> {
    let (a, b) = (unit(from)?, unit(to)?);
    if a.kind != b.kind {
        return None;
    }
    if a.kind != Kind::Temperature {
        return Some(value * a.factor / b.factor);
    }
    let celsius = match a.id {
        "f" => (value - 32.0) / 1.8,
        "k" => value - 273.15,
        _ => value,
    };
    Some(match b.id {
        "f" => celsius * 1.8 + 32.0,
        "k" => celsius + 273.15,
        _ => celsius,
    })
}

/// At most four decimals (six below 1), without trailing zeros.
pub fn number(x: f64) -> String {
    let digits = if x.abs() < 1.0 { 6 } else { 4 };
    let text = format!("{x:.digits$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.into() }
}

// ---- Alarms -----------------------------------------------------------------------------------------------------

pub const MAX_ALARMS: usize = 20;
pub const MAX_ALARM_LABEL: usize = 60;
/// An alarm that came while the agent was not running still rings if it is no older than this.
const LATE_MS: u64 = 3_600_000;
const ALARM_FILE: &str = "alarms.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Alarm {
    /// Unix time, milliseconds.
    pub at: u64,
    pub hour: u32,
    pub minute: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl Alarm {
    pub fn clock(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

/// The words of the 11 languages that put an hour below 12 into the afternoon.
const EVENING: &[&str] = &["pm", "evening", "tonight", "afternoon", "вечера", "вечер", "дня", "кешкі", "tarde", "noche", "soir", "midi", "abends", "nachmittags", "noite", "晚上", "下午", "午後", "夜", "शाम", "रात", "مساء", "مساءً"];

/// "7", "7 30", "07:30", "7 вечера": the hour and the minute.
pub fn clock(said: &str) -> Option<(u32, u32)> {
    let said = said.to_lowercase().replace("p.m.", "pm").replace("p m", "pm");
    let mut numbers = said.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse::<u32>().ok());
    let mut hour = numbers.next()??;
    let minute = match numbers.next() {
        Some(n) => n?,
        None => 0,
    };
    if numbers.next().is_some() {
        return None;
    }
    if hour < 12 && EVENING.iter().any(|w| said.contains(w)) {
        hour += 12;
    }
    (hour < 24 && minute < 60).then_some((hour, minute))
}

/// The next `hour:minute` after `now` (today or tomorrow), `now_ms` being the same moment in Unix time.
pub fn alarm_at(now: &Local, now_ms: u64, hour: u32, minute: u32) -> u64 {
    let (from, to) = (i64::from(now.hour * 60 + now.minute), i64::from(hour * 60 + minute));
    let ahead = (to - from).rem_euclid(1440);
    let ahead = if ahead == 0 { 1440 } else { ahead };
    now_ms - now_ms % 60_000 + ahead as u64 * 60_000
}

/// The alarms, kept in the folder of the settings so that they outlive a restart.
pub struct Alarms {
    path: PathBuf,
    list: Mutex<Vec<Alarm>>,
}

impl Alarms {
    pub fn load(config_dir: &std::path::Path) -> Alarms {
        let path = config_dir.join(ALARM_FILE);
        let list: Vec<Alarm> = crate::userfile::load(&path, Vec::new);
        Alarms { path, list: Mutex::new(list.into_iter().take(MAX_ALARMS).collect()) }
    }

    /// T77.6: a file that was busy is read and joined; whether that changed the list.
    fn rejoin(&self, list: &mut Vec<Alarm>) -> bool {
        let joined = crate::userfile::rejoin(&self.path, list) == Ok(true);
        if joined {
            list.sort_by_key(|a| a.at);
        }
        joined
    }

    fn save(&self, list: &mut Vec<Alarm>) {
        let written = crate::userfile::rejoin(&self.path, list).and_then(|_| {
            list.sort_by_key(|a| a.at);
            let bytes = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
            crate::userfile::write(&self.path, &bytes).map_err(|e| e.to_string())
        });
        if let Err(e) = written {
            tracing::warn!("the alarms were not saved: {e}");
        }
    }

    /// `false` when there are `MAX_ALARMS` already.
    pub fn add(&self, alarm: Alarm) -> bool {
        let mut list = self.list.lock().unwrap();
        if list.len() >= MAX_ALARMS {
            return false;
        }
        list.push(alarm);
        list.sort_by_key(|a| a.at);
        self.save(&mut list);
        true
    }

    pub fn list(&self) -> Vec<Alarm> {
        self.list.lock().unwrap().clone()
    }

    /// T78.9: a restored backup takes the place of every alarm.
    pub fn replace(&self, alarms: Vec<Alarm>) {
        let mut list = self.list.lock().unwrap();
        crate::userfile::read_again(&self.path);
        *list = alarms;
        self.save(&mut list);
    }

    /// Removes the nearest one.
    pub fn cancel_next(&self) -> Option<Alarm> {
        let mut list = self.list.lock().unwrap();
        if list.is_empty() {
            return None;
        }
        let gone = list.remove(0);
        self.save(&mut list);
        Some(gone)
    }

    /// Takes out what is due; those that are more than an hour old are dropped without ringing.
    pub fn due(&self, now_ms: u64) -> Vec<Alarm> {
        let mut list = self.list.lock().unwrap();
        if crate::userfile::is_unread(&self.path) {
            self.rejoin(&mut list);
        }
        if list.first().is_none_or(|a| a.at > now_ms) {
            return Vec::new();
        }
        let (due, later): (Vec<Alarm>, Vec<Alarm>) = list.drain(..).partition(|a| a.at <= now_ms);
        *list = later;
        self.save(&mut list);
        due.into_iter().filter(|a| now_ms - a.at <= LATE_MS).collect()
    }
}

// ---- Stopwatch --------------------------------------------------------------------------------------------------

#[derive(Default)]
pub struct Stopwatch(Mutex<Watch>);

#[derive(Default)]
struct Watch {
    since: Option<Instant>,
    before: Duration,
}

fn shown(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}.{}", s / 60, s % 60, d.subsec_millis() / 100)
    }
}

impl Stopwatch {
    pub fn run(&self, op: StopwatchOp, now: Instant) -> String {
        let mut w = self.0.lock().unwrap();
        let total = w.before + w.since.map_or(Duration::ZERO, |s| now.saturating_duration_since(s));
        let time = shown(total);
        let say = |key, text: String| answer(key, &text, &[("time", time.clone())]);
        match op {
            StopwatchOp::Start => {
                w.since.get_or_insert(now);
                answer("voice.reply.stopwatch_start", "Stopwatch started", &[])
            }
            _ if w.since.is_none() && w.before.is_zero() => answer("voice.reply.stopwatch_idle", "The stopwatch is not running", &[]),
            StopwatchOp::Stop => {
                *w = Watch { since: None, before: total };
                say("voice.reply.stopwatch_stop", format!("Stopped at {time}"))
            }
            StopwatchOp::Lap => say("voice.reply.stopwatch_lap", format!("Lap: {time}")),
            StopwatchOp::Reset => {
                *w = Watch::default();
                answer("voice.reply.stopwatch_reset", "Stopwatch reset", &[])
            }
        }
    }
}

// ---- Answers ----------------------------------------------------------------------------------------------------

pub const UNAVAILABLE: &str = "Not available on this PC";

pub fn unavailable() -> String {
    answer("voice.reply.unavailable", UNAVAILABLE, &[])
}

pub fn chance(c: Chance, roll: u32) -> String {
    match c {
        Chance::Coin if roll % 2 == 0 => answer("voice.reply.heads", "Heads", &[]),
        Chance::Coin => answer("voice.reply.tails", "Tails", &[]),
        Chance::Dice => picked(roll % 6 + 1),
        Chance::Number(max) => picked(roll % max.max(1) + 1),
    }
}

fn picked(n: u32) -> String {
    answer("voice.reply.random", &n.to_string(), &[("value", n.to_string())])
}

pub fn converted(value: f64, from: &str, to: &str) -> String {
    match convert(value, from, to) {
        Some(x) => {
            let args = [("value", number(value)), ("from", from.to_string()), ("result", number(x)), ("to", to.to_string())];
            answer("voice.reply.convert", &format!("{} {from} = {} {to}", args[0].1, args[2].1), &args)
        }
        None => answer("voice.reply.cant_convert", "These units cannot be converted into each other", &[]),
    }
}

const WEEKDAYS: [(&str, &str); 7] = [
    ("voice.reply.weekday_mon", "Monday"),
    ("voice.reply.weekday_tue", "Tuesday"),
    ("voice.reply.weekday_wed", "Wednesday"),
    ("voice.reply.weekday_thu", "Thursday"),
    ("voice.reply.weekday_fri", "Friday"),
    ("voice.reply.weekday_sat", "Saturday"),
    ("voice.reply.weekday_sun", "Sunday"),
];

pub fn info(what: Info) -> String {
    match what {
        Info::Weekday => {
            let (key, text) = WEEKDAYS[Local::now().weekday() as usize % 7];
            answer(key, text, &[])
        }
        Info::AppVersion => {
            let v = env!("CARGO_PKG_VERSION");
            answer("voice.reply.version", &format!("Version {v}"), &[("version", v.to_string())])
        }
        Info::Uptime => match win::uptime_minutes() {
            Some(m) => answer("voice.reply.uptime", &format!("The PC has been on for {} h {} min", m / 60, m % 60), &[("hours", (m / 60).to_string()), ("minutes", (m % 60).to_string())]),
            None => unavailable(),
        },
        // Connecting a UDP socket sends nothing: it only asks which address of this PC would be used.
        Info::IpLocal => match std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("192.0.2.1:9").and_then(|()| s.local_addr())) {
            Ok(a) if !a.ip().is_unspecified() => answer("voice.reply.ip", &format!("This PC: {}", a.ip()), &[("ip", a.ip().to_string())]),
            _ => unavailable(),
        },
        Info::WifiName => match win::wifi_name() {
            Some(name) => answer("voice.reply.wifi_name", &format!("Wi-Fi: {name}"), &[("name", name.clone())]),
            None => unavailable(),
        },
        Info::DiskFree(drive) => {
            let letter = drive.unwrap_or('C');
            match win::free_bytes(letter) {
                Some(bytes) => {
                    let gb = format!("{:.0}", bytes as f64 / 1_073_741_824.0);
                    answer("voice.reply.disk_free", &format!("Drive {letter}: {gb} GB free"), &[("drive", letter.to_string()), ("gb", gb.clone())])
                }
                None => unavailable(),
            }
        }
    }
}

pub use win::{app_volume, drive_exists, free_bytes, output_names, set_radio};

#[cfg(windows)]
mod win {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::Media::Audio::{eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};

    use super::super::tools::VolumeOp;

    fn with_com<T>(f: impl FnOnce() -> T) -> T {
        // SAFETY: initialised and released on this thread; `f` drops its interfaces before it returns.
        unsafe {
            let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let out = f();
            if initialised {
                CoUninitialize();
            }
            out
        }
    }

    pub fn uptime_minutes() -> Option<u64> {
        use windows::Win32::System::SystemInformation::GetTickCount64;
        // SAFETY: a plain query.
        Some(unsafe { GetTickCount64() } / 60_000)
    }

    pub fn drive_exists(letter: char) -> bool {
        use windows::Win32::Storage::FileSystem::GetLogicalDrives;
        // SAFETY: a plain query.
        let mask = unsafe { GetLogicalDrives() };
        letter.is_ascii_uppercase() && mask & (1 << (letter as u32 - 'A' as u32)) != 0
    }

    pub fn free_bytes(letter: char) -> Option<u64> {
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let mut free = 0u64;
        // SAFETY: the string and the output live through the call.
        unsafe { GetDiskFreeSpaceExW(&HSTRING::from(format!("{letter}:\\")), Some(&mut free), None, None) }.ok()?;
        Some(free)
    }

    pub fn wifi_name() -> Option<String> {
        use windows::Networking::Connectivity::NetworkInformation;
        let profile = NetworkInformation::GetInternetConnectionProfile().ok()?;
        let name = profile.WlanConnectionProfileDetails().ok()?.GetConnectedSsid().ok()?.to_string();
        (!name.is_empty()).then_some(name)
    }

    /// The names of the output devices that are connected.
    pub fn output_names() -> Vec<String> {
        use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
        with_com(|| {
            // SAFETY: COM calls on interfaces that live in this block.
            unsafe {
                let read = || -> windows::core::Result<Vec<String>> {
                    let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                    let devices = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
                    let mut names = Vec::new();
                    for i in 0..devices.GetCount()? {
                        let value = devices.Item(i)?.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?;
                        names.push(value.to_string());
                    }
                    Ok(names)
                };
                read().unwrap_or_default()
            }
        })
    }

    fn exe_of(pid: u32) -> Option<String> {
        use windows::core::PWSTR;
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        // SAFETY: the handle is closed; the buffer holds `len` characters.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let read = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
            let _ = CloseHandle(process);
            read.ok()?;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }

    /// Changes the volume of the sound sessions of one program; `Ok(None)` when it plays nothing, else the new percent.
    pub fn app_volume(name: &str, program: &str, op: VolumeOp) -> Result<Option<u8>, String> {
        with_com(|| {
            // SAFETY: COM calls on interfaces that live in this block.
            unsafe {
                let run = || -> windows::core::Result<Option<u8>> {
                    let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                    let manager: IAudioSessionManager2 = all.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
                    let sessions = manager.GetSessionEnumerator()?;
                    let mut now = None;
                    for i in 0..sessions.GetCount()? {
                        let control: IAudioSessionControl2 = sessions.GetSession(i)?.cast()?;
                        let Some(exe) = control.GetProcessId().ok().and_then(exe_of) else { continue };
                        if !super::same_program(&exe, name, program) {
                            continue;
                        }
                        let volume: ISimpleAudioVolume = control.cast()?;
                        if op == VolumeOp::Mute {
                            let muted = volume.GetMute()?.as_bool();
                            volume.SetMute(!muted, std::ptr::null())?;
                            now = Some(if muted { crate::audio::percent(volume.GetMasterVolume()?) } else { 0 });
                            continue;
                        }
                        let next = super::next_volume(crate::audio::percent(volume.GetMasterVolume()?), op);
                        volume.SetMasterVolume(crate::audio::scalar(next), std::ptr::null())?;
                        volume.SetMute(false, std::ptr::null())?;
                        now = Some(next);
                    }
                    Ok(now)
                };
                run().map_err(|e| format!("The volume did not change: {e}"))
            }
        })
    }

    /// Switches the Wi-Fi or Bluetooth radios; `false` when there is none or Windows does not allow it.
    pub fn set_radio(wifi: bool, on: bool) -> bool {
        use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
        let run = || -> windows::core::Result<bool> {
            if Radio::RequestAccessAsync()?.join()? != RadioAccessStatus::Allowed {
                return Ok(false);
            }
            let kind = if wifi { RadioKind::WiFi } else { RadioKind::Bluetooth };
            let state = if on { RadioState::On } else { RadioState::Off };
            let mut changed = false;
            for radio in Radio::GetRadiosAsync()?.join()? {
                if radio.Kind()? == kind {
                    changed = radio.SetStateAsync(state)?.join()? == RadioAccessStatus::Allowed;
                }
            }
            Ok(changed)
        };
        run().unwrap_or(false)
    }
}

#[cfg(not(windows))]
mod win {
    use super::super::tools::VolumeOp;
    pub fn uptime_minutes() -> Option<u64> {
        None
    }
    pub fn drive_exists(_: char) -> bool {
        false
    }
    pub fn free_bytes(_: char) -> Option<u64> {
        None
    }
    pub fn wifi_name() -> Option<String> {
        None
    }
    pub fn output_names() -> Vec<String> {
        Vec::new()
    }
    pub fn app_volume(_: &str, _: &str, _: VolumeOp) -> Result<Option<u8>, String> {
        Ok(None)
    }
    pub fn set_radio(_: bool, _: bool) -> bool {
        false
    }
}

/// The step of "louder" / "quieter" for one program, percent.
const APP_STEP: u8 = 10;

pub fn next_volume(now: u8, op: VolumeOp) -> u8 {
    match op {
        VolumeOp::Up => now.saturating_add(APP_STEP).min(100),
        VolumeOp::Down => now.saturating_sub(APP_STEP),
        VolumeOp::Set(v) => v.min(100),
        VolumeOp::Mute => now,
    }
}

/// Whether the process `exe` that plays sound is the program of the list (`program` may be a shortcut).
pub fn same_program(exe: &str, name: &str, program: &str) -> bool {
    let stem = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or_default().rsplit_once('.').map_or(p, |x| x.0).to_lowercase();
    let process = stem(exe);
    !process.is_empty() && (process == stem(program) || name.to_lowercase().split_whitespace().any(|w| w == process))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_are_converted() {
        for (value, from, to, want) in [
            (1.0, "km", "m", "1000"),
            (1.0, "mile", "kilometers", "1.6093"),
            (10.0, "километров", "миль", "6.2137"),
            (1.0, "дюйм", "см", "2.54"),
            (6.0, "feet", "meters", "1.8288"),
            (100.0, "см", "метры", "1"),
            (1.0, "yard", "feet", "3"),
            (25.0, "mm", "cm", "2.5"),
            (1.0, "kg", "pounds", "2.2046"),
            (16.0, "ounces", "pounds", "1"),
            (2.0, "тонны", "килограммов", "2000"),
            (500.0, "mg", "g", "0.5"),
            (0.0, "celsius", "fahrenheit", "32"),
            (100.0, "c", "f", "212"),
            (32.0, "по фаренгейту", "цельсия", "0"),
            (0.0, "c", "kelvin", "273.15"),
            (-40.0, "f", "c", "-40"),
            (1.0, "gallon", "liters", "3.7854"),
            (1500.0, "ml", "l", "1.5"),
            (4.0, "cups", "ml", "946.3529"),
            (36.0, "километров в час", "meters per second", "10"),
            (60.0, "mph", "kmh", "96.5606"),
            (10.0, "knots", "kmh", "18.52"),
            (1.0, "hectare", "square meters", "10000"),
            (1.0, "km2", "ha", "100"),
            (1.0, "acre", "square feet", "43560"),
            (2.0, "hours", "minutes", "120"),
            (1.0, "week", "days", "7"),
            (90.0, "секунд", "минуты", "1.5"),
            (1.0, "гигабайт", "мегабайт", "1024"),
            (1.0, "tb", "gb", "1024"),
            (2048.0, "kb", "mb", "2"),
            (5.0, "公里", "米", "5000"),
            (3.0, "キログラム", "グラム", "3000"),
            (1.0, "किलोमीटर", "मीटर", "1000"),
            (1.0, "كيلومتر", "متر", "1000"),
        ] {
            assert_eq!(convert(value, from, to).map(number).as_deref(), Some(want), "{value} {from} -> {to}");
        }
        assert_eq!(convert(1.0, "kg", "m"), None);
        assert_eq!(convert(1.0, "parrots", "m"), None);
    }

    #[test]
    fn no_word_means_two_units() {
        let mut seen = std::collections::HashMap::new();
        for u in UNITS {
            for w in u.words.split('|') {
                if let Some(other) = seen.insert(squash(w), u.id) {
                    assert_eq!(other, u.id, "{w}");
                }
            }
        }
    }

    #[test]
    fn an_alarm_is_today_or_tomorrow_and_outlives_a_restart() {
        let now = Local { year: 2026, month: 12, day: 8, hour: 22, minute: 30 };
        let ms = 1_000_000_000_000;
        let floor = ms - ms % 60_000;
        assert_eq!(alarm_at(&now, ms, 23, 0), floor + 30 * 60_000);
        assert_eq!(alarm_at(&now, ms, 7, 0), floor + 510 * 60_000);
        assert_eq!(alarm_at(&now, ms, 22, 30), floor + 1440 * 60_000);

        let dir = tempfile::tempdir().unwrap();
        let alarm = |at| Alarm { at, hour: 7, minute: 0, label: Some("gym".into()) };
        let book = Alarms::load(dir.path());
        assert!(book.add(alarm(ms + 5000)));
        assert!(book.add(alarm(ms + 1000)));
        let again = Alarms::load(dir.path());
        assert_eq!(again.list(), [alarm(ms + 1000), alarm(ms + 5000)]);
        assert!(again.due(ms).is_empty());
        assert_eq!(again.due(ms + 1000), [alarm(ms + 1000)]);
        assert_eq!(Alarms::load(dir.path()).list(), [alarm(ms + 5000)]);
        assert!(again.due(ms + 5000 + LATE_MS + 1).is_empty(), "too old to ring");
        assert!(again.list().is_empty());
        for _ in 0..MAX_ALARMS {
            assert!(again.add(alarm(ms)));
        }
        assert!(!again.add(alarm(ms)));
        assert!(again.cancel_next().is_some());
    }

    #[test]
    fn the_time_of_an_alarm_is_read() {
        for (said, want) in [("7", (7, 0)), ("7 30", (7, 30)), ("07:05", (7, 5)), ("7 вечера", (19, 0)), ("9 pm", (21, 0)), ("9 p m", (21, 0)), ("晚上8", (20, 0)), ("18 00", (18, 0))] {
            assert_eq!(clock(said), Some(want), "{said}");
        }
        for said in ["", "noon", "25", "7 75", "1 2 3"] {
            assert_eq!(clock(said), None, "{said}");
        }
    }

    #[test]
    fn the_stopwatch_counts_stops_and_resets() {
        let w = Stopwatch::default();
        let t = Instant::now();
        assert!(w.run(StopwatchOp::Lap, t).contains("stopwatch_idle"));
        w.run(StopwatchOp::Start, t);
        assert!(w.run(StopwatchOp::Lap, t + Duration::from_millis(61_500)).contains("01:01.5"));
        assert!(w.run(StopwatchOp::Stop, t + Duration::from_secs(70)).contains("01:10.0"));
        assert!(w.run(StopwatchOp::Lap, t + Duration::from_secs(900)).contains("01:10.0"), "stopped");
        w.run(StopwatchOp::Reset, t);
        assert!(w.run(StopwatchOp::Stop, t).contains("stopwatch_idle"));
    }

    #[test]
    fn chance_stays_in_its_range() {
        for roll in [0, 1, 5, 6, u32::MAX] {
            assert!(chance(Chance::Coin, roll).contains("heads") || chance(Chance::Coin, roll).contains("tails"));
            let n: u32 = (1..=6).find(|n| chance(Chance::Dice, roll) == picked(*n)).unwrap();
            assert!(n >= 1);
            assert!((1..=2).any(|n| chance(Chance::Number(2), roll) == picked(n)));
        }
    }

    #[test]
    fn drives_and_programs() {
        assert_eq!((drive_letter("c"), drive_letter("D:"), drive_letter("цэ"), drive_letter("д")), (Some('C'), Some('D'), Some('C'), Some('D')));
        assert_eq!((drive_letter("cd"), drive_letter("7"), drive_letter("")), (None, None, None));
        assert!(same_program("C:\\x\\Spotify.exe", "Spotify", "C:\\y\\Spotify.lnk"));
        assert!(same_program("C:\\x\\chrome.exe", "Google Chrome", "C:\\y\\Google Chrome.lnk"));
        assert!(!same_program("C:\\x\\discord.exe", "Spotify", "C:\\y\\Spotify.exe"));
        assert_eq!((next_volume(95, VolumeOp::Up), next_volume(5, VolumeOp::Down), next_volume(5, VolumeOp::Set(40))), (100, 0, 40));
    }
}
