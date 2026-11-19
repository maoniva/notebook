use crate::text::Paragraph;

pub const SEED: &str = include_str!("../seed.txt");

pub const SAMPLES: &[&str] = &[
    "Emoji: 😀 😂 🥲 🤖 👍 👍🏻 👍🏽 👍🏿 👋🏾 ❤️ ⭐️ 🎉",
    "Families and flags: 👨‍👩‍👧‍👦 👩‍👩‍👦 🧑‍🤝‍🧑 👩🏽‍💻 🏳️‍🌈 🇯🇵 🇮🇱 🇸🇦 🇫🇷 🇧🇷 🏴‍☠️",
    "日本語: 吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。",
    "中文：床前明月光，疑是地上霜。举头望明月，低头思故乡。",
    "עברית: שלום עולם, זהו משפט לבדיקת כיווניות עם English באמצע.",
    "العربية: مرحبا بالعالم، هذه جملة لاختبار الاتجاه مع English في الوسط.",
    "Accents: café, naïve, façade, jalapeño, Ångström, Øresund, Dvořák, Łódź, São Paulo.",
];

pub const MORE_SAMPLES: &[&str] = &[
    "한국어: 다람쥐 헌 쳇바퀴에 타고파. 키스의 고유조건은 입술끼리 만나야 하고 특별한 기술은 필요치 않다.",
    "ภาษาไทย: เป็นมนุษย์สุดประเสริฐเลิศคุณค่า กว่าบรรดาฝูงสัตว์เดรัจฉาน จงฝ่าฟันพัฒนาวิชาการ",
    "हिन्दी: ऋषियों को सताने वाले दुष्ट राक्षसों के राजा रावण का सर्वनाश करने वाले विष्णुवतार भगवान श्रीराम",
];

const MIXED: &str = "Mixed weights: this sentence has a bold phrase in the middle and then returns to regular text.";
const MIXED_BOLD: &str = "a bold phrase";

pub const HEADING_EVERY: usize = 12;

pub fn generate(count: usize) -> Vec<Paragraph> {
    let seeds: Vec<&str> = SEED.lines().filter(|line| !line.is_empty()).collect();
    let mut paragraphs = vec![Paragraph::bold("Rust Proto 2")];
    paragraphs.extend(SAMPLES.iter().map(|text| Paragraph::plain(text)));
    paragraphs.push(mixed());
    paragraphs.extend(MORE_SAMPLES.iter().map(|text| Paragraph::plain(text)));
    let mut section = 0;
    let mut seed = 0;
    while paragraphs.len() < count {
        if paragraphs.len() % HEADING_EVERY == 0 {
            section += 1;
            paragraphs.push(Paragraph::bold(&format!("{section}. Section {section}")));
            continue;
        }
        paragraphs.push(Paragraph::plain(seeds[seed % seeds.len()]));
        seed += 1;
    }
    paragraphs
}

fn mixed() -> Paragraph {
    let start = MIXED.find(MIXED_BOLD).unwrap_or(0);
    Paragraph {
        text: MIXED.to_owned(),
        bold: vec![start..start + MIXED_BOLD.len()],
    }
}
