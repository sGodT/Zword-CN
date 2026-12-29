// theme-lint: 0
//! Offline A4 text reports. Only hex glyph IDs from the two bundled OFL
//! fonts enter content streams; project text is never interpreted as PDF.
use std::{collections::BTreeMap, fmt::Write, io};
const FONTS: [(&str, &[u8]); 2] = [
    (
        "JetBrainsMonoNL-Regular",
        include_bytes!("../../../../assets/fonts/JetBrainsMonoNL-Regular.ttf"),
    ),
    (
        "HanUICN-Regular",
        include_bytes!("../../../../assets/fonts/HanUICN-Regular.ttf"),
    ),
];
fn stream(bytes: &[u8], extra: &str) -> Vec<u8> {
    let mut obj = format!("<< /Length {} {extra} >>\nstream\n", bytes.len()).into_bytes();
    obj.extend_from_slice(bytes);
    obj.extend_from_slice(b"\nendstream");
    obj
}

fn font(objects: &mut Vec<Vec<u8>>, index: usize, used: &BTreeMap<u16, (char, u16)>) {
    let (name, bytes) = FONTS[index];
    let id = objects.len() + 1;
    let widths = used
        .iter()
        .map(|(gid, (_, w))| format!("{gid} [{w}] "))
        .collect::<String>();
    objects.push(format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>",id+1,id+4).into_bytes());
    objects.push(format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {} 0 R /CIDToGIDMap /Identity /W [{widths}] >>",id+2).into_bytes());
    objects.push(format!("<< /Type /FontDescriptor /FontName /{name} /Flags 4 /FontBBox [-1200 -500 2200 1450] /ItalicAngle 0 /Ascent 1000 /Descent -300 /CapHeight 730 /StemV 80 /FontFile2 {} 0 R >>",id+3).into_bytes());
    objects.push(stream(bytes, &format!("/Length1 {}", bytes.len())));
    let mut map = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin begincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /ZwordUnicode def /CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    for chunk in used.iter().collect::<Vec<_>>().chunks(80) {
        writeln!(map, "{} beginbfchar", chunk.len()).unwrap();
        for (gid, (ch, _)) in chunk {
            write!(map, "<{gid:04X}> <").unwrap();
            for unit in ch.encode_utf16(&mut [0; 2]) {
                write!(map, "{unit:04X}").unwrap();
            }
            map.push_str(">\n");
        }
        map.push_str("endbfchar\n");
    }
    map.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
    objects.push(stream(map.as_bytes(), ""));
}

pub(super) fn encode(text: &str) -> io::Result<Vec<u8>> {
    let faces = FONTS.map(|(_, data)| ttf_parser::Face::parse(data, 0).expect("embedded UI font"));
    let mut used = [BTreeMap::new(), BTreeMap::new()];
    let mut rows = vec![String::new()];
    for line in text.split('\n') {
        let mut width = 0u32;
        let mut last = None;
        for c in line
            .replace('\t', "    ")
            .chars()
            .filter(|c| !c.is_control())
        {
            let Some((i, glyph)) = faces
                .iter()
                .enumerate()
                .find_map(|(i, f)| f.glyph_index(c).map(|g| (i, g)))
            else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "U+{:04X} · {}",
                        c as u32,
                        super::tr("Missing glyph. Export as HTML instead.")
                    ),
                ));
            };
            let face = &faces[i];
            let w = (u32::from(face.glyph_hor_advance(glyph).unwrap_or(face.units_per_em())) * 1000
                / u32::from(face.units_per_em())) as u16;
            used[i].insert(glyph.0, (c, w));
            if width + u32::from(w) > 45000 {
                rows.push(String::new());
                width = 0;
                last = None;
            }
            let row = rows.last_mut().unwrap();
            if last != Some(i) {
                write!(row, " /F{i} 11 Tf ").unwrap();
                last = Some(i);
            }
            write!(row, "<{:04X}> Tj ", glyph.0).unwrap();
            width += u32::from(w);
        }
        rows.push(String::new());
    }
    rows.pop();
    let mut objects = vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(), vec![]];
    for (i, glyphs) in used.iter().enumerate() {
        font(&mut objects, i, glyphs);
    }
    let mut kids = String::new();
    for (page, chunk) in rows.chunks(40).enumerate() {
        let id = objects.len() + 1;
        write!(kids, "{id} 0 R ").unwrap();
        let mut content = String::from("0.07 0.39 0.40 rg 48 793 499 3 re f\nBT\n");
        for (i, line) in chunk.iter().enumerate() {
            let ink = if page == 0 && i == 0 {
                "0.07 0.39 0.40"
            } else {
                "0.09 0.16 0.24"
            };
            writeln!(content, "{ink} rg 1 0 0 1 48 {} Tm {line}", 766 - i * 18).unwrap();
        }
        content.push_str("ET\n");
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F0 3 0 R /F1 8 0 R >> >> /Contents {} 0 R >>",id+1).into_bytes());
        objects.push(stream(content.as_bytes(), ""));
    }
    objects[1] = format!(
        "<< /Type /Pages /Count {} /Kids [{kids}] >>",
        rows.len().div_ceil(40)
    )
    .into_bytes();
    let mut out = b"%PDF-1.7\n%\x80\x81\x82\x83\n".to_vec();
    let size = objects.len() + 1;
    let mut refs = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for (i, obj) in objects.into_iter().enumerate() {
        writeln!(refs, "{:010} 00000 n ", out.len()).unwrap();
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(obj);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("{refs}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
            .as_bytes(),
    );
    Ok(out)
}

#[test]
fn chinese_pdf_has_valid_xref_and_page_breaks() {
    let data = encode(&"Zword-CN 1.0.0   ·   项目笔记 0x400 \n".repeat(44)).unwrap();
    let tail = String::from_utf8_lossy(&data[data.len() - 1600..]);
    let at = tail
        .split("startxref\n")
        .nth(1)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .parse::<usize>()
        .unwrap();
    assert!(data[at..].starts_with(b"xref\n0 17\n"));
    for (i, line) in String::from_utf8_lossy(&data[at..])
        .lines()
        .skip(3)
        .take(16)
        .enumerate()
    {
        let pos = line[..10].parse::<usize>().unwrap();
        assert!(data[pos..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
    }
}
