//! "Exportar para planilha": the games of the list in a file of Excel.
//! Not CSV: there, dates and decimals change with the language of Windows.

use rust_xlsxwriter::{ExcelDateTime, Format, Workbook, Worksheet, XlsxError};
use serde::Deserialize;

/// One game, as the interface sends it. Dates are AAAA-MM-DD.
#[derive(Deserialize, Default)]
pub struct Line {
    /// none for a game that Steam does not have
    pub id: Option<u32>,
    pub jogo: String,
    pub lojas: String,
    pub status: String,
    pub nota: Option<f64>,
    pub quando: Option<String>,
    pub onde: String,
    pub jogou: Option<f64>,
    pub ultima: Option<String>,
    pub campanha: Option<f64>,
    pub completo: Option<f64>,
    pub metacritic: Option<f64>,
    pub steam: Option<f64>,
    pub proton: String,
    pub estilo: String,
    pub ano: Option<f64>,
    pub chegou: Option<String>,
    pub marcas: String,
}

const COLUMNS: [(&str, f64); 18] = [
    ("Jogo", 42.0),
    ("Status", 16.0),
    ("Sua nota", 10.0),
    ("Zerado ou abandonado em", 25.0),
    ("Onde jogou", 18.0),
    ("Horas jogadas", 16.0),
    ("Jogou pela última vez", 22.0),
    ("Campanha (horas)", 18.0),
    ("Completo (horas)", 18.0),
    ("Metacritic", 12.0),
    ("Steam (% positivas)", 20.0),
    ("ProtonDB (Steam Deck)", 23.0),
    ("Estilo", 26.0),
    ("Lançamento", 13.0),
    ("Chegou à biblioteca", 20.0),
    ("Mecânicas e temas", 48.0),
    ("Página na Steam", 46.0),
    ("Lojas", 20.0),
];

pub fn build(lines: &[Line]) -> Result<Vec<u8>, String> {
    write(lines).map_err(|e| format!("não consegui montar a planilha: {e}"))
}

fn write(lines: &[Line]) -> Result<Vec<u8>, XlsxError> {
    let mut book = Workbook::new();
    let s = book.add_worksheet();
    s.set_name("Jogos")?;
    let head = Format::new().set_bold();
    let day = Format::new().set_num_format("dd/mm/yyyy");
    for (c, (title, width)) in COLUMNS.iter().enumerate() {
        s.write_string_with_format(0, c as u16, *title, &head)?;
        s.set_column_width(c as u16, *width)?;
    }
    for (r, l) in (1u32..).zip(lines) {
        // text always as text: a name that starts with "=" must not become a formula
        for (c, v) in [(0, &l.jogo), (1, &l.status), (4, &l.onde), (11, &l.proton), (12, &l.estilo), (15, &l.marcas), (17, &l.lojas)] {
            if !v.is_empty() {
                s.write_string(r, c, v)?;
            }
        }
        for (c, v) in [(2, l.nota), (5, l.jogou), (7, l.campanha), (8, l.completo), (9, l.metacritic), (10, l.steam), (13, l.ano)] {
            if let Some(v) = v {
                s.write_number(r, c, v)?;
            }
        }
        for (c, v) in [(3, &l.quando), (6, &l.ultima), (14, &l.chegou)] {
            date(s, r, c, v, &day)?;
        }
        if let Some(id) = l.id {
            s.write_string(r, 16, format!("https://store.steampowered.com/app/{id}"))?;
        }
    }
    s.set_freeze_panes(1, 1)?;
    s.autofilter(0, 0, lines.len() as u32, COLUMNS.len() as u16 - 1)?;
    book.save_to_buffer()
}

fn date(s: &mut Worksheet, r: u32, c: u16, v: &Option<String>, f: &Format) -> Result<(), XlsxError> {
    if let Some(v) = v {
        s.write_datetime_with_format(r, c, ExcelDateTime::parse_from_str(v)?, f)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use calamine::{Data, Reader, Xlsx};

    #[test]
    fn the_sheet_has_numbers_dates_and_plain_text() {
        let full = Line {
            lojas: "Epic".into(),
            jogo: "=1+1 é \"nome\"".into(),
            status: "Zerei".into(),
            nota: Some(0.0),
            quando: Some("2019-05-03".into()),
            campanha: Some(7.5),
            ..Default::default()
        };
        let bytes = build(&[full, Line { id: Some(9), jogo: "Outro".into(), ..Default::default() }]).unwrap();
        let mut book: Xlsx<_> = Xlsx::new(std::io::Cursor::new(bytes)).unwrap();
        assert!(book.worksheet_formula("Jogos").unwrap().is_empty());
        let s = book.worksheet_range("Jogos").unwrap();
        assert_eq!(s.get_size(), (3, 18));
        assert_eq!(s.get((0, 3)), Some(&Data::String("Zerado ou abandonado em".into())));
        assert_eq!(s.get((1, 0)), Some(&Data::String("=1+1 é \"nome\"".into())));
        assert_eq!((s.get((1, 2)), s.get((1, 7))), (Some(&Data::Float(0.0)), Some(&Data::Float(7.5))));
        let Some(Data::DateTime(d)) = s.get((1, 3)) else { panic!("não é data") };
        assert_eq!(d.as_f64(), 43_588.0); // 3 de maio de 2019
        assert_eq!((s.get((1, 16)), s.get((1, 17))), (Some(&Data::Empty), Some(&Data::String("Epic".into()))));
        assert_eq!(s.get((2, 3)), Some(&Data::Empty));
        assert_eq!(s.get((2, 16)), Some(&Data::String("https://store.steampowered.com/app/9".into())));
    }

    #[test]
    fn a_wrong_date_is_an_error() {
        assert!(build(&[Line { ultima: Some("ontem".into()), ..Default::default() }]).is_err());
        assert!(build(&[]).is_ok());
    }
}
