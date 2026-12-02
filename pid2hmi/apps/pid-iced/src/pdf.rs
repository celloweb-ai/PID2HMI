//! Experimental local text import via Poppler. No OCR, rendering or CAD reconstruction.
use crate::domain::{Instrument, Project};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
const MAX_XML: u64 = 16_000_000;
const PREFIXES: &[&str] = &[
    "FT", "FIT", "FI", "FIC", "FG", "PT", "PIT", "PI", "PIC", "PG", "PCV", "PSV", "PVSV", "LT",
    "LIT", "LI", "LIC", "LG", "TT", "TIT", "TI", "TIC", "SDV", "XV", "SY", "XY", "SPG", "SPS",
    "SPH", "SPX", "SPD",
];
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfSource {
    pub page: usize,
    pub bbox: [f64; 4],
    pub page_size: [f64; 2],
    pub coordinates: String,
    pub raw_text: String,
    pub method: String,
}
struct Word {
    text: String,
    b: [f64; 4],
}
impl Word {
    fn h(&self) -> f64 {
        self.b[3] - self.b[1]
    }
    fn cx(&self) -> f64 {
        (self.b[0] + self.b[2]) / 2.0
    }
    fn cy(&self) -> f64 {
        (self.b[1] + self.b[3]) / 2.0
    }
}
fn canonical(s: &str) -> Option<String> {
    pid_isa::parse_tag(s).ok().map(|t| t.full_code())
}
fn numeric(s: &str) -> bool {
    s.len() <= 32
        && s.bytes().take_while(|b| b.is_ascii_digit()).count() >= 3
        && canonical(&format!("PIT-{s}")).is_some()
}
fn attr(n: roxmltree::Node<'_, '_>, key: &str) -> Result<f64, String> {
    let v: f64 = n
        .attribute(key)
        .ok_or_else(|| format!("PDF: missing {key}"))?
        .parse()
        .map_err(|_| format!("PDF: invalid {key}"))?;
    if !v.is_finite() {
        return Err("PDF: non-finite coordinate".into());
    }
    Ok(v)
}
fn emit(
    p: &mut Project,
    seen: &mut HashMap<String, usize>,
    tag: String,
    s: PdfSource,
) -> Result<(), String> {
    if let Some(&i) = seen.get(&tag) {
        p.instruments[i].pdf_sources.push(s);
    } else {
        if p.instruments.len() >= 2000 {
            return Err("PDF: maximum 2000 candidates / máximo de 2000 candidatas".into());
        }
        seen.insert(tag.clone(), p.instruments.len());
        p.instruments.push(Instrument {
            tag,
            function: String::new(),
            unit: String::new(),
            decision: "pending".into(),
            layer: format!("PDF page {} — pt, top-left", s.page),
            handle: String::new(),
            x: Some(s.bbox[0]),
            y: Some(s.bbox[1]),
            pdf_sources: vec![s],
        });
    }
    Ok(())
}
pub fn parse_bbox(name: &str, xml: &str) -> Result<Project, String> {
    if xml.len() as u64 > MAX_XML {
        return Err("PDF: XHTML above 16 MB".into());
    }
    let clean = if let Some(start) = xml.find("<!DOCTYPE") {
        let end = start + xml[start..].find('>').ok_or("PDF: invalid doctype")? + 1;
        if xml[start..end].contains('[') {
            return Err("PDF: internal DTD rejected".into());
        }
        format!("{}{}", &xml[..start], &xml[end..])
    } else {
        xml.to_string()
    };
    let doc = roxmltree::Document::parse(&clean).map_err(|e| format!("PDF XML: {e}"))?;
    let pages: Vec<_> = doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "page")
        .collect();
    if pages.is_empty() || pages.len() > 20 {
        return Err("PDF: expected 1–20 pages / esperado 1–20 páginas".into());
    }
    let mut p = Project {
        name: name.into(),
        instruments: vec![],
    };
    let mut seen = HashMap::new();
    let mut total = 0;
    for (page_no, page) in pages.into_iter().enumerate() {
        let size = [attr(page, "width")?, attr(page, "height")?];
        if size.iter().any(|v| *v <= 0.0) {
            return Err("PDF: invalid page size".into());
        }
        let mut words = Vec::new();
        for n in page
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "word")
        {
            total += 1;
            if total > 50_000 {
                return Err("PDF: maximum 50000 words".into());
            }
            let b = [
                attr(n, "xMin")?,
                attr(n, "yMin")?,
                attr(n, "xMax")?,
                attr(n, "yMax")?,
            ];
            let text = n.text().unwrap_or("").trim().to_string();
            if !text.is_empty() && b[2] > b[0] && b[3] > b[1] {
                words.push(Word { text, b });
            }
        }
        let numbers: Vec<_> = words
            .iter()
            .enumerate()
            .filter(|(_, w)| numeric(&w.text))
            .map(|(i, _)| i)
            .collect();
        if numbers.len() > 5000 {
            return Err("PDF: too many numeric IDs on one page".into());
        }
        let mut proposals: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, w) in words.iter().enumerate() {
            if let Some(tag) =
                canonical(&w.text).filter(|_| pid_isa::normalize_tag_text(&w.text).contains('-'))
            {
                emit(
                    &mut p,
                    &mut seen,
                    tag,
                    PdfSource {
                        page: page_no + 1,
                        bbox: w.b,
                        page_size: size,
                        coordinates: "pt; origin=top-left; y=down; Poppler page frame".into(),
                        raw_text: w.text.clone(),
                        method: "whole_word".into(),
                    },
                )?;
            }
            if w.text.split('/').count() > 3 || !w.text.split('/').all(|s| PREFIXES.contains(&s)) {
                continue;
            }
            let h = w.h();
            let matches: Vec<_> = numbers
                .iter()
                .copied()
                .filter(|&j| {
                    let n = &words[j];
                    let dy = n.cy() - w.cy();
                    dy >= 0.6 * h
                        && dy <= 2.2 * h
                        && (n.cx() - w.cx()).abs() <= h
                        && n.h() >= 0.65 * h
                        && n.h() <= 1.5 * h
                })
                .collect();
            if matches.len() == 1 {
                proposals.entry(matches[0]).or_default().push(i);
            }
        }
        let mut pairs: Vec<_> = proposals.into_iter().collect();
        pairs.sort_by_key(|(j, _)| *j);
        for (j, prefixes) in pairs {
            if prefixes.len() != 1 {
                continue;
            }
            let w = &words[prefixes[0]];
            let n = &words[j];
            let compound = w.text.contains('/');
            let joined = format!("{}-{}", w.text, n.text);
            let tag = if compound {
                joined
            } else {
                let Some(t) = canonical(&joined) else {
                    continue;
                };
                t
            };
            emit(
                &mut p,
                &mut seen,
                tag,
                PdfSource {
                    page: page_no + 1,
                    bbox: [
                        w.b[0].min(n.b[0]),
                        w.b[1].min(n.b[1]),
                        w.b[2].max(n.b[2]),
                        w.b[3].max(n.b[3]),
                    ],
                    page_size: size,
                    coordinates: "pt; origin=top-left; y=down; Poppler page frame".into(),
                    raw_text: format!("{}\n{}", w.text, n.text),
                    method: if compound {
                        "spatial_compound_unresolved"
                    } else {
                        "spatial_candidate"
                    }
                    .into(),
                },
            )?;
        }
    }
    if p.instruments.is_empty() {
        return Err("PDF: no supported text tags; OCR not implemented / nenhuma tag textual suportada; OCR não implementado".into());
    }
    Ok(p)
}
pub fn import(path: &Path) -> Result<Project, String> {
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    if !path.is_file() || path.metadata().map_err(|e| e.to_string())?.len() > 2_000_000 {
        return Err("PDF: maximum 2 MB / máximo de 2 MB".into());
    }
    let mut header = [0; 5];
    std::fs::File::open(&path)
        .and_then(|mut f| f.read_exact(&mut header))
        .map_err(|e| e.to_string())?;
    if &header != b"%PDF-" {
        return Err("Invalid PDF signature / Assinatura PDF inválida".into());
    }
    let output = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
    let stdout = output.reopen().map_err(|e| e.to_string())?;
    let mut child = Command::new("pdftotext")
        .args(["-bbox-layout", "-enc", "UTF-8", "-f", "1", "-l", "21"])
        .arg(&path)
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            format!(
                "PDF: install Poppler pdftotext on PATH / instale Poppler pdftotext no PATH: {e}"
            )
        })?;
    let start = Instant::now();
    let status = loop {
        let length = match output.as_file().metadata() {
            Ok(m) => m.len(),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.to_string());
            }
        };
        if start.elapsed() > Duration::from_secs(30) || length > MAX_XML {
            let _ = child.kill();
            let _ = child.wait();
            return Err("PDF: extraction timeout (30 s) or output above 16 MB / limite de extração excedido".into());
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.to_string());
            }
        }
    };
    if !status.success() {
        return Err(
            "PDF extraction failed: invalid, protected or unsupported PDF / falha na extração PDF"
                .into(),
        );
    }
    let mut bytes = Vec::new();
    output
        .reopen()
        .map_err(|e| e.to_string())?
        .take(MAX_XML + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_XML {
        return Err("PDF: XHTML above 16 MB".into());
    }
    let xml = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    parse_bbox(
        &path.file_name().unwrap_or_default().to_string_lossy(),
        &xml,
    )
}
pub async fn choose() -> Result<Option<Project>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("PDF", &["pdf"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::Builder::new()
        .name("pdf-import".into())
        .spawn(move || {
            let _ = tx.send(import(&path));
        })
        .map_err(|e| e.to_string())?;
    rx.await
        .map_err(|_| "PDF worker stopped / Worker PDF interrompido".to_string())?
        .map(Some)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn word(s: &str, x: f64, y: f64) -> String {
        format!(
            "<word xMin='{x}' yMin='{y}' xMax='{}' yMax='{}'>{s}</word>",
            x + 12.0,
            y + 6.0
        )
    }
    fn xml(s: &str) -> String {
        format!("<doc xmlns='http://www.w3.org/1999/xhtml'><page width='200' height='200'>{s}</page></doc>")
    }
    #[test]
    fn split_is_pending() {
        let p = parse_bbox(
            "test",
            &xml(&(word("PIT", 10.0, 10.0) + &word("3326-41", 10.0, 16.0))),
        )
        .unwrap();
        let i = &p.instruments[0];
        assert_eq!(i.tag, "PIT-3326-41");
        assert_eq!(i.decision, "pending");
        assert!(i.function.is_empty() && i.unit.is_empty());
        assert_eq!(i.pdf_sources[0].bbox, [10.0, 10.0, 22.0, 22.0]);
    }
    #[test]
    fn compound_not_expanded() {
        let p = parse_bbox(
            "test",
            &xml(&(word("LG/LIT", 10.0, 10.0) + &word("3326-17", 10.0, 16.0))),
        )
        .unwrap();
        assert_eq!(p.instruments.len(), 1);
        assert_eq!(p.instruments[0].tag, "LG/LIT-3326-17");
        assert_eq!(
            p.instruments[0].pdf_sources[0].method,
            "spatial_compound_unresolved"
        );
    }
    #[test]
    fn ambiguous_number_rejected() {
        assert!(parse_bbox(
            "test",
            &xml(&(word("PIT", 10.0, 10.0)
                + &word("3326-41", 10.0, 16.0)
                + &word("3326-42", 11.0, 16.0)))
        )
        .is_err());
    }
    #[test]
    fn shared_number_rejected() {
        assert!(parse_bbox(
            "test",
            &xml(&(word("PIT", 10.0, 10.0)
                + &word("PI", 11.0, 10.0)
                + &word("3326-41", 10.0, 16.0)))
        )
        .is_err());
    }
    #[test]
    fn duplicates_keep_sources() {
        let p = parse_bbox(
            "test",
            &xml(&(word("PIT-3326-41", 10.0, 10.0) + &word("PIT-3326-41", 70.0, 10.0))),
        )
        .unwrap();
        assert_eq!(p.instruments.len(), 1);
        assert_eq!(p.instruments[0].pdf_sources.len(), 2);
    }
    #[test]
    fn empty_and_dtd_rejected() {
        assert!(parse_bbox("test", &xml("")).is_err());
        assert!(parse_bbox("test", "<!DOCTYPE doc [<!ENTITY x 'test'>]><doc/>").is_err());
    }
    #[test]
    fn poppler_doctype_supported() {
        let s=format!("<!DOCTYPE html PUBLIC '-//W3C//DTD XHTML 1.0 Transitional//EN' 'http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd'>{}",xml(&word("PIT-3326-41",10.0,10.0)));
        assert!(parse_bbox("test", &s).is_ok());
    }
    #[test]
    fn pages_limited() {
        assert!(parse_bbox(
            "test",
            &format!(
                "<doc>{}</doc>",
                "<page width='200' height='200'/>".repeat(21)
            )
        )
        .is_err());
    }
    #[test]
    fn source_serializes() {
        let p = parse_bbox("test", &xml(&word("PIT-3326-41", 10.0, 10.0))).unwrap();
        let s = serde_json::to_string(&p).unwrap();
        assert!(s.contains("pdf_sources"));
        let q: Project = serde_json::from_str(&s).unwrap();
        assert_eq!(q.instruments[0].pdf_sources.len(), 1);
    }
    #[test]
    #[ignore = "requires local reference PDF and Poppler; PDF is not distributed"]
    fn local_reference_pdf() {
        let file = std::env::var_os("PID2HMI_TEST_PDF").expect("Set PID2HMI_TEST_PDF");
        let p = import(Path::new(&file)).unwrap();
        for t in [
            "PIT-3326-41",
            "PIT-3326-42",
            "PIT-3326-43",
            "PCV-3326-01",
            "PCV-3326-04",
            "LG/LIT-3326-17",
            "SPG-332611",
            "XY-3371A-99",
        ] {
            assert!(p.instruments.iter().any(|i| i.tag == t), "Missing {t}");
        }
        assert!(p.instruments.iter().all(|i| i.decision == "pending"
            && i.function.is_empty()
            && i.unit.is_empty()
            && !i.pdf_sources.is_empty()));
    }
}
