const UNITS: [&str; 20] = [
    "zero",
    "um",
    "dois",
    "três",
    "quatro",
    "cinco",
    "seis",
    "sete",
    "oito",
    "nove",
    "dez",
    "onze",
    "doze",
    "treze",
    "catorze",
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
];
const TENS: [&str; 10] = [
    "",
    "",
    "vinte",
    "trinta",
    "quarenta",
    "cinquenta",
    "sessenta",
    "setenta",
    "oitenta",
    "noventa",
];
const HUNDREDS: [&str; 10] = [
    "",
    "cento",
    "duzentos",
    "trezentos",
    "quatrocentos",
    "quinhentos",
    "seiscentos",
    "setecentos",
    "oitocentos",
    "novecentos",
];
const SCALES: [(&str, &str); 5] = [
    ("", ""),
    ("mil", "mil"),
    ("milhão", "milhões"),
    ("bilhão", "bilhões"),
    ("trilhão", "trilhões"),
];
const ORDINALS: [&str; 11] = [
    "", "primeiro", "segundo", "terceiro", "quarto", "quinto", "sexto", "sétimo", "oitavo", "nono",
    "décimo",
];
const MOST: u64 = 1_000_000_000_000_000;

fn below_thousand(number: usize) -> String {
    if number == 100 {
        return "cem".to_string();
    }
    let (hundreds, rest) = (number / 100, number % 100);
    let mut parts = Vec::new();
    if hundreds > 0 {
        parts.push(HUNDREDS[hundreds]);
    }
    if rest >= 20 {
        parts.push(TENS[rest / 10]);
    }
    let unit = if rest >= 20 { rest % 10 } else { rest };
    if unit > 0 {
        parts.push(UNITS[unit]);
    }
    parts.join(" e ")
}

pub fn cardinal(number: u64) -> String {
    if number == 0 {
        return UNITS[0].to_string();
    }
    if number >= MOST {
        return digits(&number.to_string());
    }
    let mut groups = Vec::new();
    let mut rest = number;
    while rest > 0 {
        groups.push((rest % 1000) as usize);
        rest /= 1000;
    }
    let lowest = groups.iter().position(|group| *group > 0).unwrap_or(0);
    let mut said = String::new();
    for (scale, group) in groups
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, group)| **group > 0)
    {
        if !said.is_empty() {
            let joined = scale == lowest && (*group <= 100 || group % 100 == 0);
            said.push_str(if joined { " e " } else { " " });
        }
        let (one, many) = SCALES[scale];
        match (scale, group) {
            (0, _) => said.push_str(&below_thousand(*group)),
            (1, 1) => said.push_str(one),
            (_, 1) => said.push_str(&format!("um {one}")),
            _ => said.push_str(&format!("{} {many}", below_thousand(*group))),
        }
    }
    said
}

pub fn feminine(number: u64) -> String {
    let said = cardinal(number).replace("entos", "entas");
    if let Some(start) = said.strip_suffix("dois") {
        return format!("{start}duas");
    }
    match said == "um" || said.ends_with(" um") {
        true => format!("{said}a"),
        false => said,
    }
}

pub fn digits(text: &str) -> String {
    let found = text.chars().filter_map(|letter| letter.to_digit(10));
    let names: Vec<&str> = found.map(|digit| UNITS[digit as usize]).collect();
    names.join(" ")
}

pub fn ordinal(number: u64, feminine: bool) -> Option<String> {
    let at = usize::try_from(number).ok()?;
    let found = ORDINALS.get(at).filter(|name| !name.is_empty())?;
    Some(match feminine {
        true => format!("{}a", found.trim_end_matches('o')),
        false => (*found).to_string(),
    })
}

pub fn decimal(text: &str) -> Option<String> {
    let (whole, part) = match text.split_once(',') {
        Some((whole, part)) => (whole, Some(part)),
        None => (text, None),
    };
    let number: u64 = whole.replace('.', "").parse().ok()?;
    let whole = cardinal(number);
    let Some(part) = part else {
        return Some(whole);
    };
    let zeros = part.chars().take_while(|letter| *letter == '0').count();
    let rest = match part[zeros..].parse::<u64>() {
        Ok(rest) if part.len() <= 3 => cardinal(rest),
        Ok(_) => digits(&part[zeros..]),
        Err(_) => String::new(),
    };
    let said = format!("{whole} vírgula {}{rest}", "zero ".repeat(zeros));
    Some(said.trim_end().to_string())
}

pub fn money(text: &str, names: [&str; 2]) -> Option<String> {
    let (whole, part) = text.split_once(',').unwrap_or((text, "0"));
    let number: u64 = whole.replace('.', "").parse().ok()?;
    let cents: u64 = match part.len() {
        1 => part.parse::<u64>().ok()? * 10,
        2 => part.parse().ok()?,
        _ => return None,
    };
    let of = match number >= 1_000_000 && number.is_multiple_of(1_000_000) {
        true => "de ",
        false => "",
    };
    let name = if number == 1 { names[0] } else { names[1] };
    let whole = format!("{} {of}{name}", cardinal(number));
    let coin = if cents == 1 { "centavo" } else { "centavos" };
    Some(match (number, cents) {
        (_, 0) => whole,
        (0, _) => format!("{} {coin}", cardinal(cents)),
        _ => format!("{whole} e {} {coin}", cardinal(cents)),
    })
}
