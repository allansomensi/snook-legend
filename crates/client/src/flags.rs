//! Country flags from the bundled atlas (flag-icons, MIT licence).

use macroquad::prelude::*;
use snook_legend_proto::{COUNTRIES, FLAG_COLUMNS, FLAG_H, FLAG_W, country_index};

use crate::sheet::{Cells, Edge, Lazy};

const PNG: &[u8] = include_bytes!("../assets/flags.png");

/// How the flags lie in the bundled image (see tools/gen_countries.py).
fn cells() -> Cells {
    Cells {
        w: FLAG_W as usize,
        h: FLAG_H as usize,
        margin: 0,
        columns: FLAG_COLUMNS as usize,
        count: COUNTRIES.len(),
        edge: Edge::Repeat,
    }
}

thread_local! {
    static SHEET: Lazy = const { Lazy::new(PNG, cells) };
}

/// Draws the flag of `code` with its top-left corner at (`x`, `y`) and the
/// given height (4:3). Nothing is drawn for an unknown or empty code.
pub fn draw(code: &str, x: f32, y: f32, h: f32) -> bool {
    let Some(i) = country_index(code) else { return false };
    let w = h * 4.0 / 3.0;
    let a = crate::paint::alpha();
    crate::paint::draw_rectangle(
        x - 0.5,
        y - 0.5,
        w + 1.0,
        h + 1.0,
        Color::new(0.0, 0.0, 0.0, 0.5),
    );
    SHEET.with(|s| s.draw(i, Rect::new(x, y, w, h), Color::new(1.0, 1.0, 1.0, a), 0.0));
    true
}

/// Width of a flag drawn `h` high.
pub fn width(h: f32) -> f32 {
    h * 4.0 / 3.0
}

/// The country's name in the interface language.
pub fn name(code: &str) -> &'static str {
    use crate::i18n::Lang;
    let Some(i) = country_index(code) else { return "" };
    let lang = crate::i18n::lang();
    match lang {
        Lang::English => COUNTRIES[i].1,
        Lang::Portuguese => COUNTRIES[i].2,
        Lang::Spanish if spanish(COUNTRIES[i].0).is_some() => {
            spanish(COUNTRIES[i].0).unwrap_or(COUNTRIES[i].1)
        }
        _ => crate::country_names::NAMES
            .iter()
            .find(|(l, _)| *l == lang.code())
            .and_then(|(_, names)| names.get(i))
            .filter(|n| !n.is_empty())
            .copied()
            .unwrap_or(COUNTRIES[i].1),
    }
}

/// Spanish names where they differ from English; English otherwise.
pub fn spanish(code: &str) -> Option<&'static str> {
    Some(match code {
        "AR" => "Argentina",
        "BO" => "Bolivia",
        "BR" => "Brasil",
        "CL" => "Chile",
        "CO" => "Colombia",
        "CR" => "Costa Rica",
        "CU" => "Cuba",
        "DO" => "República Dominicana",
        "EC" => "Ecuador",
        "SV" => "El Salvador",
        "GT" => "Guatemala",
        "HN" => "Honduras",
        "MX" => "México",
        "NI" => "Nicaragua",
        "PA" => "Panamá",
        "PY" => "Paraguay",
        "PE" => "Perú",
        "PR" => "Puerto Rico",
        "UY" => "Uruguay",
        "VE" => "Venezuela",
        "US" => "Estados Unidos",
        "CA" => "Canadá",
        "ES" => "España",
        "PT" => "Portugal",
        "FR" => "Francia",
        "DE" => "Alemania",
        "IT" => "Italia",
        "GB" => "Reino Unido",
        "IE" => "Irlanda",
        "NL" => "Países Bajos",
        "BE" => "Bélgica",
        "CH" => "Suiza",
        "AT" => "Austria",
        "SE" => "Suecia",
        "NO" => "Noruega",
        "DK" => "Dinamarca",
        "FI" => "Finlandia",
        "PL" => "Polonia",
        "RU" => "Rusia",
        "UA" => "Ucrania",
        "TR" => "Turquía",
        "GR" => "Grecia",
        "JP" => "Japón",
        "CN" => "China",
        "KR" => "Corea del Sur",
        "IN" => "India",
        "PH" => "Filipinas",
        "AU" => "Australia",
        "NZ" => "Nueva Zelanda",
        "ZA" => "Sudáfrica",
        "EG" => "Egipto",
        "MA" => "Marruecos",
        "AO" => "Angola",
        "MZ" => "Mozambique",
        "CV" => "Cabo Verde",
        "GQ" => "Guinea Ecuatorial",
        // The rest of the world (from the ISO 3166 names in Spanish, in
        // their everyday form).
        "AE" => "Emiratos Árabes Unidos",
        "AF" => "Afganistán",
        "AG" => "Antigua y Barbuda",
        "AI" => "Anguila",
        "AQ" => "Antártida",
        "AS" => "Samoa Estadounidense",
        "AX" => "Islas Åland",
        "AZ" => "Azerbaiyán",
        "BA" => "Bosnia y Herzegovina",
        "BD" => "Bangladés",
        "BH" => "Baréin",
        "BJ" => "Benín",
        "BL" => "San Bartolomé",
        "BM" => "Bermudas",
        "BN" => "Brunéi",
        "BQ" => "Caribe Neerlandés",
        "BT" => "Bután",
        "BV" => "Isla Bouvet",
        "BW" => "Botsuana",
        "BY" => "Bielorrusia",
        "BZ" => "Belice",
        "CC" => "Islas Cocos (Keeling)",
        "CD" => "República Democrática del Congo",
        "CF" => "República Centroafricana",
        "CG" => "República del Congo",
        "CI" => "Costa de Marfil",
        "CK" => "Islas Cook",
        "CM" => "Camerún",
        "CW" => "Curazao",
        "CX" => "Isla de Navidad",
        "CY" => "Chipre",
        "CZ" => "Chequia",
        "DJ" => "Yibuti",
        "DZ" => "Argelia",
        "EH" => "Sahara Occidental",
        "ET" => "Etiopía",
        "FJ" => "Fiyi",
        "FK" => "Islas Malvinas",
        "FM" => "Micronesia",
        "FO" => "Islas Feroe",
        "GA" => "Gabón",
        "GD" => "Granada",
        "GF" => "Guayana Francesa",
        "GL" => "Groenlandia",
        "GP" => "Guadalupe",
        "GW" => "Guinea-Bisáu",
        "HM" => "Islas Heard y McDonald",
        "HR" => "Croacia",
        "HT" => "Haití",
        "HU" => "Hungría",
        "IM" => "Isla de Man",
        "IO" => "Territorio Británico del Océano Índico",
        "IQ" => "Irak",
        "IR" => "Irán",
        "IS" => "Islandia",
        "JO" => "Jordania",
        "KE" => "Kenia",
        "KG" => "Kirguistán",
        "KH" => "Camboya",
        "KM" => "Comoras",
        "KN" => "San Cristóbal y Nieves",
        "KP" => "Corea del Norte",
        "KY" => "Islas Caimán",
        "KZ" => "Kazajistán",
        "LB" => "Líbano",
        "LC" => "Santa Lucía",
        "LS" => "Lesoto",
        "LT" => "Lituania",
        "LU" => "Luxemburgo",
        "LV" => "Letonia",
        "LY" => "Libia",
        "MC" => "Mónaco",
        "MD" => "Moldavia",
        "MF" => "San Martín (Francia)",
        "MH" => "Islas Marshall",
        "MK" => "Macedonia del Norte",
        "ML" => "Malí",
        "MP" => "Islas Marianas del Norte",
        "MQ" => "Martinica",
        "MU" => "Mauricio",
        "MV" => "Maldivas",
        "MW" => "Malaui",
        "MY" => "Malasia",
        "NC" => "Nueva Caledonia",
        "NE" => "Níger",
        "NF" => "Isla Norfolk",
        "OM" => "Omán",
        "PF" => "Polinesia Francesa",
        "PG" => "Papúa Nueva Guinea",
        "PK" => "Pakistán",
        "PM" => "San Pedro y Miquelon",
        "PN" => "Islas Pitcairn",
        "PS" => "Palestina",
        "PW" => "Palaos",
        "QA" => "Catar",
        "RE" => "Reunión",
        "RO" => "Rumanía",
        "RW" => "Ruanda",
        "SA" => "Arabia Saudita",
        "SB" => "Islas Salomón",
        "SD" => "Sudán",
        "SG" => "Singapur",
        "SI" => "Eslovenia",
        "SJ" => "Svalbard y Jan Mayen",
        "SK" => "Eslovaquia",
        "SL" => "Sierra Leona",
        "SR" => "Surinam",
        "SS" => "Sudán del Sur",
        "ST" => "Santo Tomé y Príncipe",
        "SX" => "San Martín (Países Bajos)",
        "SY" => "Siria",
        "SZ" => "Esuatini",
        "TC" => "Islas Turcas y Caicos",
        "TF" => "Territorios Franceses del Sur",
        "TH" => "Tailandia",
        "TJ" => "Tayikistán",
        "TL" => "Timor Oriental",
        "TM" => "Turkmenistán",
        "TN" => "Túnez",
        "TT" => "Trinidad y Tobago",
        "TW" => "Taiwán",
        "UM" => "Islas menores alejadas de EE. UU.",
        "UZ" => "Uzbekistán",
        "VA" => "Ciudad del Vaticano",
        "VC" => "San Vicente y las Granadinas",
        "VG" => "Islas Vírgenes Británicas",
        "VI" => "Islas Vírgenes de EE. UU.",
        "WF" => "Wallis y Futuna",
        "ZW" => "Zimbabue",
        _ => return None,
    })
}

/// The country of the operating system's locale ("pt-BR" → "BR").
pub fn system_country() -> String {
    crate::util::system_locale()
        .and_then(|l| {
            l.split(['-', '_'])
                .nth(1)
                .map(|c| c.to_uppercase())
                .filter(|c| c.len() == 2 && country_index(c).is_some())
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_flag_shows_a_line_of_the_next() {
        crate::sheet::tests::no_picture_shows_its_neighbour(super::PNG, super::cells());
    }
}
