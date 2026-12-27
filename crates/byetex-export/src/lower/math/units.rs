//! Unit symbols, as far as they are plain letters.

const BASES: &[&str] = &[
    "m", "s", "g", "A", "K", "V", "W", "J", "N", "Pa", "Hz", "eV", "T", "C", "F", "H", "S", "mol",
    "M", "L", "l", "bar", "B", "b", "Bq", "Gy", "Sv", "cal", "Da", "pc", "bit", "Wb", "yr", "Torr",
];
const PREFIXES: &[&str] = &["f", "p", "n", "m", "k", "M", "G", "T"];
const OTHERS: &[&str] = &[
    "cm", "dm", "dB", "dBm", "dBi", "dl", "dL", "cd", "lm", "lx", "rad", "sr", "min", "h", "d",
    "ha", "hPa", "ppm", "ppb", "rpm", "arcsec", "arcmin", "atm", "wt", "px", "bits", "bytes",
];

/// Two capitals are an abbreviation, but for these.
const CAPITALS: &[&str] = &[
    "GB", "GJ", "GV", "GW", "MB", "MJ", "MV", "MW", "TB", "TJ", "TV", "TW",
];

/// `GHz`, `g cm`; several stand apart.
pub fn is_unit(text: &str) -> bool {
    !text.is_empty() && text.split(' ').all(one)
}

fn one(word: &str) -> bool {
    let capitals = word.len() == 2 && word.bytes().all(|b| b.is_ascii_uppercase());
    // No picohenry.
    word != "pH"
        && (!capitals || CAPITALS.contains(&word))
        && (OTHERS.contains(&word)
            || BASES.contains(&word)
            || PREFIXES
                .iter()
                .any(|p| word.strip_prefix(p).is_some_and(|w| BASES.contains(&w))))
}
