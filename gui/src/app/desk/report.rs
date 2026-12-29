// theme-lint: 0
use super::*;
mod pdf;

fn summary(p: &Project) -> String {
    let mut lines = vec![
        format!("Zword-CN {}   /   {}", env!("CARGO_PKG_VERSION"), p.name),
        String::new(),
        format!("{}  ·  {}", tr("Files"), p.files.len()),
    ];
    for path in &p.files {
        if let Some(name) = path.file_name() {
            lines.push(format!("  {}", name.to_string_lossy()));
        }
    }
    lines.extend([
        String::new(),
        format!("{}  ·  {}", tr("Notes"), p.notes.len()),
    ]);
    for (i, n) in p.notes.iter().enumerate() {
        lines.push(format!(
            "\n{:02}    {}    {:#x}    {}    {}",
            i + 1,
            n.file,
            n.address,
            n.label,
            n.category
        ));
        lines.push(n.body.clone());
    }
    lines.join("\n")
}

fn html(s: &str) -> String {
    let escaped = s
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'"><title>Zword-CN</title><style>body{{font:16px/1.65 system-ui,sans-serif;color:#172536;max-width:960px;margin:5% auto;padding:0 5%}}pre{{font:inherit;white-space:pre-wrap;overflow-wrap:anywhere;border-top:4px solid #15766b;padding-top:1rem}}pre::first-line{{font-size:1.5rem;font-weight:700}}</style></head><body><pre>{escaped}</pre></body></html>"#
    )
}

fn markdown(s: &str) -> String {
    let fence = "`".repeat(
        s.split(|c| c != '`')
            .map(str::len)
            .max()
            .unwrap_or(0)
            .max(2)
            + 1,
    );
    format!("# Zword-CN\n\n{fence}text\n{s}\n{fence}\n")
}

impl Desk {
    pub(super) fn report(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.chinese_report, tr("Chinese reading report"));
        if !self.chinese_report {
            ui.checkbox(&mut self.verified_only, tr("Verified findings only"));
        }
        let p = &self.data.projects[self.data.selected];
        let s = if self.chinese_report {
            dashboard::chinese(p)
        } else if self.verified_only {
            let approved = p.verified();
            format!(
                "{}\n{} · {} / {}\n\n{}",
                tr("Verified findings only"),
                tr("Verified"),
                approved.notes.len(),
                p.notes.len(),
                summary(&approved)
            )
        } else {
            summary(p)
        };
        ui.label(text::caption(tr(
            "Preview includes file names and current notes. Check the text before sharing.",
        )));
        ui.horizontal_wrapped(|ui| {
            for (ext, title) in [("md", "Markdown"), ("html", "HTML"), ("pdf", "PDF")] {
                if ui.button(title).clicked()
                    && let Some(path) = crate::file_dialog::new()
                        .set_file_name(format!("Zword-CN.{ext}"))
                        .add_filter(title, &[ext])
                        .save_file()
                {
                    let saved = (|| -> std::io::Result<()> {
                        let data = match ext {
                            "md" => markdown(&s).into_bytes(),
                            "html" => html(&s).into_bytes(),
                            _ => pdf::encode(&s)?,
                        };
                        if !path
                            .extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case(ext))
                        {
                            return Err(std::io::ErrorKind::InvalidInput.into());
                        }
                        let mut tmp = tempfile::NamedTempFile::new_in(
                            path.parent().unwrap_or(Path::new(".")),
                        )?;
                        std::io::Write::write_all(&mut tmp, &data)?;
                        tmp.as_file().sync_all()?;
                        tmp.persist(&path)?;
                        Ok(())
                    })();
                    self.status = match saved {
                        Ok(()) => format!("{}  {}", tr("Saved"), path.display()),
                        Err(e) => format!("{}  {e}", tr("Export failed")),
                    };
                }
            }
        });
        widgets::rule(ui);
        ui.add(egui::Label::new(s).wrap().selectable(true));
    }
}

#[test]
fn exported_text_keeps_markup_inert_and_omits_directories() {
    let project = Project {
        name: "<script>alert('x')</script>".into(),
        files: vec![PathBuf::from("secret/demo.o")],
        notes: vec![],
        ..Default::default()
    };
    let s = summary(&project);
    assert!(!s.contains("secret"));
    assert!(!html(&s).contains("<script>"));
    assert!(markdown("```").contains("````text"));
}
