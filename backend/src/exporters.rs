use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;

use crate::error::{AppError, AppResult};

pub enum Cell {
    Text(String),
    Num(Decimal),
}

pub struct Table {
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
    pub total: Option<(String, Decimal)>,
}

impl Table {
    pub fn new(title: &str, headers: &[&str]) -> Self {
        Self {
            title: title.into(),
            headers: headers.iter().map(|h| h.to_string()).collect(),
            rows: Vec::new(),
            total: None,
        }
    }
    pub fn push(&mut self, row: Vec<Cell>) {
        self.rows.push(row);
    }
}

fn csv_safe(value: &str) -> String {
    let needs_quote = value.contains([',', '"', '\n', ';']);
    let mut v = value.to_string();
    // formula injection guard (DOC 16.C)
    if v.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        v = format!("'{v}");
    }
    if needs_quote || v.contains('"') {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v
    }
}

pub fn write_csv(path: &str, table: &Table) -> AppResult<()> {
    let mut out = String::from("\u{feff}"); // UTF-8 BOM for spreadsheet compatibility
    out.push_str(&table.headers.iter().map(|h| csv_safe(h)).collect::<Vec<_>>().join(","));
    out.push('\n');
    for row in &table.rows {
        let cells: Vec<String> = row
            .iter()
            .map(|c| match c {
                Cell::Text(t) => csv_safe(t),
                Cell::Num(n) => format!("{n:.2}"),
            })
            .collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    if let Some((label, value)) = &table.total {
        out.push_str(&format!("{},{:.2}\n", csv_safe(label), value));
    }
    std::fs::write(path, out).map_err(|e| AppError::Internal(e.to_string()))
}

pub fn write_xlsx(path: &str, tables: &[Table]) -> AppResult<()> {
    use rust_xlsxwriter::{Format, Workbook};
    let mut workbook = Workbook::new();
    let header_fmt = Format::new().set_bold().set_background_color(0xECFDF5);
    let money_fmt = Format::new().set_num_format("#,##0.00");

    for table in tables {
        let sheet = workbook.add_worksheet();
        let name = &table.title[..table.title.len().min(31)];
        sheet.set_name(name).map_err(|e| AppError::Internal(e.to_string()))?;
        for (col, header) in table.headers.iter().enumerate() {
            sheet
                .write_string_with_format(0, col as u16, header, &header_fmt)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            sheet
                .set_column_width(col as u16, 18)
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }
        for (r, row) in table.rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                match cell {
                    Cell::Text(t) => {
                        sheet
                            .write_string((r + 1) as u32, c as u16, t)
                            .map_err(|e| AppError::Internal(e.to_string()))?;
                    }
                    Cell::Num(n) => {
                        sheet
                            .write_number_with_format((r + 1) as u32, c as u16, n.to_f64().unwrap_or(0.0), &money_fmt)
                            .map_err(|e| AppError::Internal(e.to_string()))?;
                    }
                }
            }
        }
        let last_row = table.rows.len() as u32;
        if !table.rows.is_empty() {
            sheet
                .autofilter(0, 0, last_row, (table.headers.len().saturating_sub(1)) as u16)
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }
        if let Some((label, value)) = &table.total {
            let r = last_row + 2;
            sheet
                .write_string_with_format(r, 0, label, &header_fmt)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            sheet
                .write_number_with_format(r, 1, value.to_f64().unwrap_or(0.0), &money_fmt)
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }
    }
    workbook.save(path).map_err(|e| AppError::Internal(e.to_string()))
}

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201c}' | '\u{201d}' => out.push('"'),
            '\u{2013}' | '\u{2014}' => out.push('-'),
            '\u{2026}' => out.push_str("..."),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// Pecah teks menjadi baris maksimal `max` karakter (aman ASCII setelah escape).
fn wrap_line(s: &str, max: usize) -> Vec<String> {
    if s.chars().count() <= max {
        return vec![s.to_string()];
    }
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > max {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.extend(word.chars().take(max));
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Minimal, dependency-free PDF writer: Helvetica text lines with pagination.
pub fn write_pdf(path: &str, title: &str, subtitle: &str, tables: &[Table]) -> AppResult<()> {
    const W: f32 = 595.0;
    const H: f32 = 842.0;
    const M: f32 = 40.0;
    const LH: f32 = 11.0;

    let mut pages: Vec<String> = Vec::new();
    let mut content = String::new();
    let mut y = H - M;

    let new_page = |content: &mut String, pages: &mut Vec<String>| {
        if !content.is_empty() {
            pages.push(std::mem::take(content));
        }
        content.push_str("BT\n");
    };
    new_page(&mut content, &mut pages);
    // header of first page
    let raw = |s: &str, size: f32, y: &mut f32, content: &mut String| {
        content.push_str(&format!(
            "/F1 {size} Tf 1 0 0 1 {:.1} {:.1} Tm ({}) Tj\n",
            M,
            *y,
            pdf_escape(s)
        ));
        *y -= LH;
    };

    raw(title, 14.0, &mut y, &mut content);
    raw(subtitle, 9.0, &mut y, &mut content);
    y -= 6.0;

    for table in tables {
        if y < M + 40.0 {
            content.push_str("ET\n");
            pages.push(std::mem::take(&mut content));
            content.push_str("BT\n");
            y = H - M;
        }
        raw(&table.title, 11.0, &mut y, &mut content);
        y -= 2.0;
        let header_line = table.headers.join("  |  ");
        for part in wrap_line(&header_line, 110) {
            raw(&part, 8.5, &mut y, &mut content);
        }
        for row in &table.rows {
            if y < M + 20.0 {
                content.push_str("ET\n");
                pages.push(std::mem::take(&mut content));
                content.push_str("BT\n");
                y = H - M;
            }
            let line = row
                .iter()
                .map(|c| match c {
                    Cell::Text(t) => t.clone(),
                    Cell::Num(n) => format!("{n:.2}"),
                })
                .collect::<Vec<_>>()
                .join("  |  ");
            for part in wrap_line(&line, 110) {
                if y < M + 12.0 {
                    content.push_str("ET\n");
                    pages.push(std::mem::take(&mut content));
                    content.push_str("BT\n");
                    y = H - M;
                }
                raw(&part, 8.0, &mut y, &mut content);
            }
        }
        if let Some((label, value)) = &table.total {
            raw(&format!("{label}: {value:.2}"), 9.0, &mut y, &mut content);
        }
        y -= 8.0;
    }
    content.push_str("ET\n");
    pages.push(content);

    let page_count = pages.len();
    let mut objects: Vec<String> = Vec::new();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..page_count).map(|i| format!("{} 0 R", 4 + i * 2)).collect();
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {page_count} >>",
        kids.join(" ")
    ));
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into());
    for i in 0..page_count {
        let content_obj = 5 + i * 2;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_obj} 0 R >>"
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            pages[i].len(),
            pages[i]
        ));
    }

    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (idx, obj) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{}\nendobj\n", idx + 1, obj));
    }
    let xref_pos = pdf.len();
    pdf.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
    for off in offsets {
        pdf.push_str(&format!("{off:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
        objects.len() + 1
    ));
    std::fs::write(path, pdf.as_bytes()).map_err(|e| AppError::Internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::csv_safe;

    #[test]
    fn guards_formula_injection() {
        assert_eq!(csv_safe("=1+1"), "'=1+1");
        assert_eq!(csv_safe("@cmd"), "'@cmd");
        assert_eq!(csv_safe("-5"), "'-5");
    }

    #[test]
    fn quotes_when_needed() {
        assert_eq!(csv_safe("makan, minum"), "\"makan, minum\"");
        assert_eq!(csv_safe("kata \"kutip\""), "\"kata \"\"kutip\"\"\"");
        assert_eq!(csv_safe("biasa"), "biasa");
    }

    #[test]
    fn pdf_ascii_and_wrap() {
        use super::{pdf_escape, wrap_line};
        assert_eq!(pdf_escape("Rp — “kopi” 🚀"), "Rp - \"kopi\" ?");
        assert_eq!(pdf_escape("a(b)\\"), "a\\(b\\)\\\\");
        let long = "kata ".repeat(40);
        let lines = wrap_line(&long, 30);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| l.chars().count() <= 30));
    }
}
