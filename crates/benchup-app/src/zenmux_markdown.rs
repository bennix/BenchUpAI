use super::*;
use egui::text::LayoutJob;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use ratex_types::{color::Color, math_style::MathStyle};
pub(super) type Formulas =
    std::collections::HashMap<(String, bool, bool), Option<egui::TextureHandle>>;

fn formula_image(src: &str, display: bool, dark: bool) -> Option<egui::ColorImage> {
    if src.len() > 4096 {
        return None;
    }
    let ast = ratex_parser::parser::parse(src).ok()?;
    let options = ratex_layout::LayoutOptions {
        style: if display {
            MathStyle::Display
        } else {
            MathStyle::Text
        },
        color: if dark { Color::WHITE } else { Color::BLACK },
        ..Default::default()
    };
    let list = ratex_layout::to_display_list(&ratex_layout::layout(&ast, &options));
    if list.width > 140. || list.height + list.depth > 25. {
        return None;
    }
    let png = ratex_render::render_to_png(
        &list,
        &ratex_render::RenderOptions {
            font_size: 16.,
            device_pixel_ratio: 2.,
            padding: 1.,
            background_color: Color::new(0., 0., 0., 0.),
            ..Default::default()
        },
    )
    .ok()?;
    let img = image::load_from_memory(&png).ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    ))
}

enum Run {
    Text(LayoutJob),
    Math(String, bool),
    Link(String, String),
}
fn paragraph(ui: &mut egui::Ui, runs: &mut Vec<Run>, job: &mut LayoutJob, formulas: &mut Formulas) {
    if !job.is_empty() {
        runs.push(Run::Text(std::mem::take(job)));
    }
    if runs.is_empty() {
        return;
    }
    let max = ui.available_width();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        for run in runs.drain(..) {
            match run {
                Run::Text(j) => {
                    ui.add(egui::Label::new(j).wrap());
                }
                Run::Link(label, url) => {
                    ui.hyperlink_to(label, url);
                }
                Run::Math(src, display) => {
                    let dark = ui.visuals().dark_mode;
                    let key = (src.clone(), display, dark);
                    let tex = formulas.entry(key).or_insert_with(|| {
                        formula_image(&src, display, dark).map(|img| {
                            ui.ctx().load_texture(
                                "zenmux_formula",
                                img,
                                egui::TextureOptions::LINEAR,
                            )
                        })
                    });
                    if let Some(tex) = tex {
                        let sz = tex.size_vec2() * 0.5;
                        ui.add(
                            egui::Image::new(&*tex).fit_to_exact_size(sz * (max / sz.x).min(1.)),
                        )
                        .on_hover_text(src);
                    } else {
                        ui.monospace(src);
                    }
                }
            }
        }
    });
}
// CommonMark treats backslash parentheses as punctuation escapes. Convert
// paired TeX delimiters before parsing, preserving literal code examples.
fn tex_delimiters(source: &str) -> std::borrow::Cow<'_, str> {
    if !source.contains(r"\(") && !source.contains(r"\[") {
        return source.into();
    }
    let mut protected = Vec::new();
    for (event, span) in Parser::new(source).into_offset_iter() {
        if matches!(event, Event::Code(_) | Event::Start(Tag::CodeBlock(_))) {
            protected.push(span);
        }
    }
    let mut out = String::new();
    let mut pos = 0;
    let mut ranges = protected.into_iter().peekable();
    while pos < source.len() {
        while ranges.peek().is_some_and(|r| r.end <= pos) {
            ranges.next();
        }
        if let Some(r) = ranges.peek()
            && pos >= r.start
        {
            out.push_str(&source[pos..r.end]);
            pos = r.end;
            continue;
        }
        let end = ranges.peek().map_or(source.len(), |r| r.start);
        let rest = &source[pos..end];
        let pair = [(r"\(", r"\)", "$"), (r"\[", r"\]", "$$")]
            .into_iter()
            .find(|(open, _, _)| rest.starts_with(open));
        if let Some((open, close, marker)) = pair
            && let Some(n) = rest[open.len()..].find(close)
        {
            out.push_str(marker);
            out.push_str(&rest[open.len()..open.len() + n]);
            out.push_str(marker);
            pos += open.len() + n + close.len();
        } else {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            pos += ch.len_utf8();
        }
    }
    out.into()
}
pub(super) fn show(ui: &mut egui::Ui, source: &str, formulas: &mut Formulas) {
    let mut job = LayoutJob::default();
    let mut runs = Vec::new();
    let (mut bold, mut italic, mut heading, mut code) = (false, false, 0u8, false);
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut link = None::<(String, String)>;
    let source = tex_delimiters(source);
    for event in Parser::new_ext(&source, Options::ENABLE_MATH) {
        let text = match event {
            Event::Start(Tag::Strong) => {
                bold = true;
                continue;
            }
            Event::End(TagEnd::Strong) => {
                bold = false;
                continue;
            }
            Event::Start(Tag::Emphasis) => {
                italic = true;
                continue;
            }
            Event::End(TagEnd::Emphasis) => {
                italic = false;
                continue;
            }
            Event::Start(Tag::Heading { level, .. }) => {
                heading = level as u8;
                continue;
            }
            Event::Start(Tag::CodeBlock(_)) => {
                code = true;
                continue;
            }
            Event::Start(Tag::List(start)) => {
                lists.push(start);
                continue;
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
                continue;
            }
            Event::Start(Tag::Item) => {
                if let Some(Some(n)) = lists.last_mut() {
                    let prefix = format!("{n}. ");
                    *n += 1;
                    prefix
                } else {
                    "• ".into()
                }
            }
            Event::Start(Tag::Link { dest_url, .. })
                if dest_url.starts_with("https://") || dest_url.starts_with("http://") =>
            {
                link = Some((String::new(), dest_url.into_string()));
                continue;
            }
            Event::End(TagEnd::Link) => {
                if let Some((label, url)) = link.take() {
                    if !job.is_empty() {
                        runs.push(Run::Text(std::mem::take(&mut job)));
                    }
                    runs.push(Run::Link(label, url));
                }
                continue;
            }
            Event::End(
                TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::CodeBlock | TagEnd::Item,
            ) => {
                paragraph(ui, &mut runs, &mut job, formulas);
                heading = 0;
                code = false;
                continue;
            }
            Event::InlineMath(ref s) | Event::DisplayMath(ref s) => {
                let display = matches!(event, Event::DisplayMath(_));
                if display {
                    paragraph(ui, &mut runs, &mut job, formulas);
                } else if !job.is_empty() {
                    runs.push(Run::Text(std::mem::take(&mut job)));
                }
                runs.push(Run::Math(s.to_string(), display));
                if display {
                    paragraph(ui, &mut runs, &mut job, formulas);
                }
                continue;
            }
            Event::Code(s) => {
                RichText::new(s.as_ref()).code().append_to(
                    &mut job,
                    ui.style(),
                    Default::default(),
                    egui::Align::Center,
                );
                continue;
            }
            Event::HardBreak => "\n".into(),
            Event::SoftBreak => " ".into(),
            Event::Text(s) => s.into_string(),
            Event::Rule => {
                paragraph(ui, &mut runs, &mut job, formulas);
                ui.separator();
                continue;
            }
            _ => continue,
        };
        if let Some((label, _)) = &mut link {
            label.push_str(&text);
            continue;
        }
        let mut rich = RichText::new(text);
        if bold || heading > 0 {
            rich = rich.strong();
        }
        if heading > 0 {
            rich = rich.size((23. - f32::from(heading)).max(16.));
        }
        if italic {
            rich = rich.italics();
        }
        if code {
            rich = rich.code();
        }
        rich.append_to(
            &mut job,
            ui.style(),
            Default::default(),
            egui::Align::Center,
        );
    }
    paragraph(ui, &mut runs, &mut job, formulas);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alternate_delimiters_preserve_code() {
        assert_eq!(
            tex_delimiters(r"area \(a b\) and `\(x\)`"),
            r"area $a b$ and `\(x\)`"
        );
    }
    #[test]
    fn fraction_typesets_to_pixels() {
        let img = formula_image(r"\frac{x^2}{\sqrt{2}}", true, false).unwrap();
        assert!(img.size[1] > 35 && img.pixels.iter().any(|p| p.a() > 0));
    }
}
