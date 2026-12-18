//! Citar un pasaje: se elige el texto, se añade un comentario si se quiere,
//! y la cita queda en la página «Citas y notas» del libro.
use super::*;
use crate::icons::Icon;

pub struct Cite {
    a: i64,
    b: i64,
    text: String,
    place: String,
    note: Edit,
    t: f32,
    closing: bool,
}

const CARD_W: f32 = 580.0;
const QUOTE_LINES: usize = 6;

impl Reader {
    /// Abre la ventanita para citar el tramo `a..b`.
    pub(super) fn start_cite(&mut self, app: &mut App, a: i64, b: i64) {
        let (a, b) = (a.min(b), a.max(b));
        // el pasaje tal cual, con los párrafos y sin espacios de sobra
        let raw = self.content.slice(a, b);
        let text = raw.split('\n').map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n");
        if text.is_empty() {
            return;
        }
        let chap = self.toc.iter().rfind(|t| t.loc <= a).map(|t| t.title.trim().to_string()).unwrap_or_default();
        let pct = (self.content.progress(a) * 100.0).round().clamp(0.0, 100.0);
        let place = if chap.is_empty() { format!("{pct} %") } else { format!("{chap}  ·  {pct} %") };
        self.close_pop();
        self.cite = Some(Cite { a, b, text, place, note: Edit::default(), t: 0.0, closing: false });
        app.ui.focus = Some(id("cite-note"));
        app.ui.redraw = true;
    }

    pub(super) fn cite_frame(&mut self, app: &mut App) {
        let Some(mut c) = self.cite.take() else { return };
        let open = !c.closing;
        let t = app.ui.tween(&mut c.t, open, if open { 0.20 } else { 0.14 });
        if c.closing && t <= 0.0 {
            if app.ui.focus == Some(id("cite-note")) {
                app.ui.focus = None;
            }
            return;
        }
        let e = if open { ease_out(t) } else { ease_io(t) };
        let th = app.ui.th;
        let full = app.ui.full();
        let was = app.ui.enabled;
        app.ui.enabled = was && open;

        // velo
        app.ui.d.fill(full, 0.0, Color::BLACK.a(0.38 * e));

        let w = CARD_W.min(full.w - 48.0);
        let inner = w - 64.0;
        let mut quote = app.ui.t.wrap(fonts().title_i, 19.0, &c.text, inner - 20.0, 0);
        if quote.len() > QUOTE_LINES {
            quote.truncate(QUOTE_LINES);
            if let Some(l) = quote.last_mut() {
                *l = format!("{}…", l.trim_end_matches(|ch: char| !ch.is_alphanumeric()));
            }
        }
        let note_lines = app.ui.t.wrap(fonts().ui, 15.0, &c.note.text, inner - 28.0, 0).len().clamp(3, 7);
        let qh = quote.len() as f32 * 29.0;
        let nh = note_lines as f32 * 22.0 + 26.0;
        let h = 70.0 + qh + 26.0 + nh + 84.0;
        let r = rect(full.cx() - w / 2.0, (full.h - h) * 0.44, w, h);

        app.ui.d.push_alpha(e);
        app.ui.d.push_xf(0.965 + 0.035 * e, r.cx(), r.cy(), 0.0, (1.0 - e) * 14.0);
        app.ui.d.shadow(r.off(0.0, 18.0), 22.0, 60.0, Color::BLACK.a(0.45));
        app.ui.d.boxed(r, 22.0, th.raised, 1.0, th.line);

        // cabecera
        let x = r.x + 32.0;
        let mut y = r.y + 40.0;
        app.ui.icon(Icon::Quote, x + 10.0, y, 20.0, th.accent);
        app.ui.text(fonts().ui_b, 17.0, x + 30.0, y, "Nueva cita", th.text);
        let pw = inner - 170.0;
        let place = app.ui.t.fit(fonts().ui, 12.5, &c.place, pw);
        app.ui.text_r(fonts().ui, 12.5, r.r() - 32.0, y, &place, th.text3);
        y += 30.0;

        // el pasaje
        app.ui.d.fill(rect(x, y, 3.0, qh), 1.5, th.accent.a(0.85));
        for (i, l) in quote.iter().enumerate() {
            app.ui.text(fonts().title_i, 19.0, x + 20.0, y + 14.0 + i as f32 * 29.0, l, th.text);
        }
        y += qh + 26.0;

        // comentario
        let box_r = rect(x, y, inner, nh);
        let eid = id("cite-note");
        let focused = app.ui.focus == Some(eid);
        let f = app.ui.anim(id("cite-f"), focused as i32 as f32, 14.0);
        app.ui.d.boxed(box_r, 14.0, th.text.a(0.04 + 0.02 * f), 1.0, th.line.mix(th.accent.a(0.55), f));
        let body = rect(box_r.x + 14.0, box_r.y + 13.0, box_r.w - 28.0, box_r.h - 26.0);
        if c.note.text.is_empty() {
            app.ui.text(fonts().ui, 15.0, body.x, body.y + 11.0, "¿Qué te dijo esta frase? Escribe un comentario (opcional)", th.text3);
        }
        // Ctrl+Intro crea; se mira antes de que el cuadro lo tome como salto de línea
        let create_key = open && app.ui.ctrl_key(NamedKey::Enter);
        let esc = open && app.ui.key(NamedKey::Escape);
        app.ui.clip(body.grow(4.0), 0.0);
        app.ui.edit(eid, body, &mut c.note, true, fonts().ui, 15.0, th.text, th.accent);
        app.ui.unclip();
        y += nh + 24.0;

        // pie
        app.ui.text(fonts().ui, 12.5, x, y + 22.0, "Ctrl + Intro para crear", th.text3);
        let cw = app.ui.btn_w("Crear cita", true) + 30.0;
        let create = app.ui.button(id("cite-ok"), rect(r.r() - 32.0 - cw, y, cw, 46.0), Btn::Primary, Some(Icon::Quote), "Crear cita");
        let kw = app.ui.btn_w("Cancelar", false) + 28.0;
        let cancel = app.ui.button(id("cite-no"), rect(r.r() - 44.0 - cw - kw, y, kw, 46.0), Btn::Ghost, None, "Cancelar");

        // un clic fuera cierra si aún no se ha escrito nada
        let outside = open && app.ui.enabled && app.ui.input.pressed && !app.ui.hover(r) && c.note.text.trim().is_empty();
        if app.ui.hover(r) && app.ui.input.pressed && app.ui.active.is_none() {
            app.ui.active = Some(id("cite-card"));
        }
        app.ui.d.pop_xf();
        app.ui.d.pop_alpha();
        app.ui.enabled = was;

        if open && (create || create_key) {
            let mut clip = Clip { book: self.id, quote: true, a: c.a, b: c.b, text: c.text.clone(), note: c.note.text.trim().to_string(), place: c.place.clone(), ..Default::default() };
            app.db.save_clip(&mut clip);
            *app.clip_n.entry(self.id).or_default() += 1;
            self.clips.push(clip);
            app.ui.toast("Cita guardada en «Citas y notas»");
            c.closing = true;
            app.ui.focus = None;
        } else if open && (cancel || esc || outside) {
            c.closing = true;
            app.ui.focus = None;
        }
        app.ui.redraw = true;
        self.cite = Some(c);
    }
}

impl Reader {
    /// En página individual: cada cita deja una pestaña en el borde de la hoja,
    /// a la altura de su primera línea, una raya junto a las líneas citadas
    /// y, en el margen, su comentario como una anotación a lápiz.
    pub(super) fn cite_marks(&mut self, app: &mut App, ik: &Ink, over_ui: bool) {
        if self.clips.is_empty() {
            return;
        }
        let th = app.ui.th;
        let placed = self.placed.clone();
        let mut hover_any: Option<(i64, i64)> = None;
        for p in &placed {
            let sheet = p.sheet();
            // las que empiezan en esta hoja, de arriba abajo
            let mut here: Vec<(Clip, Vec<Rect>)> = vec![];
            for c in &self.clips {
                let rs = rects(p, &self.content, c.a, c.b);
                if rs.is_empty() {
                    continue;
                }
                // raya junto a lo citado (también en la hoja donde continúa)
                let top = rs.iter().map(|r| r.y).fold(f32::MAX, f32::min);
                let bot = rs.iter().map(|r| r.b()).fold(f32::MIN, f32::max);
                let left = match p {
                    Placed::Flow { o, .. } => o.0,
                    _ => rs.iter().map(|r| r.x).fold(f32::MAX, f32::min),
                };
                let hv = app.ui.anim(idx("cm-h", c.id as usize), 0.0, 0.0);
                app.ui.d.fill(rect(left - 16.0, top + 3.0, 2.0, bot - top - 6.0), 1.0, ik.accent.a(0.40 + 0.45 * hv));
                let starts = match p {
                    Placed::Flow { flow, range, .. } => range.contains(&flow.line_of(c.a.max(0) as u32)),
                    Placed::Fixed { page, .. } => loc_page(c.a) == *page,
                };
                if starts {
                    here.push((c.clone(), rs));
                }
            }
            here.sort_by(|a, b| a.1[0].y.total_cmp(&b.1[0].y));
            let cx = sheet.r() + 30.0;
            let avail = app.ui.w - cx - 28.0;
            let cw = avail.min(270.0);
            let mut floor = sheet.y + 8.0;
            for (c, rs) in here {
                let line_y = rs[0].y;
                let wid = idx("cm-h", c.id as usize);
                // la anotación: el comentario, o el comienzo de la cita si no lo hay
                let (font, size, lh, body, col) = if c.note.is_empty() {
                    (fonts().title_i, 14.5, 21.0, c.text.clone(), th.text3)
                } else {
                    (fonts().ui, 13.5, 20.0, c.note.clone(), th.text2)
                };
                let hv = app.ui.anim(wid, 0.0, 0.0);
                let max_lines = if hv > 0.5 { 14 } else if c.note.is_empty() { 2 } else { 4 };
                let mut lines = if cw >= 120.0 { app.ui.t.wrap(font, size, &body, cw - 26.0, 0) } else { vec![] };
                if lines.len() > max_lines {
                    lines.truncate(max_lines);
                    if let Some(l) = lines.last_mut() {
                        *l = format!("{}…", l.trim_end_matches(|ch: char| !ch.is_alphanumeric()));
                    }
                }
                let ch = if lines.is_empty() { 26.0 } else { 34.0 + lines.len() as f32 * lh + 10.0 };
                let y = line_y.max(floor);
                let card = rect(cx - 8.0, y - 6.0, if lines.is_empty() { 30.0 } else { cw + 8.0 }, ch);
                let tab = rect(sheet.r() - 1.0, line_y - 2.0, 19.0, 34.0);
                let over = !over_ui && app.ui.enabled && (app.ui.over(card) || app.ui.over(tab));
                let hv = app.ui.anim(wid, over as i32 as f32, 14.0);
                let born = app.ui.anim_from(idx("cm-in", c.id as usize), 0.0, 1.0, 8.0);
                app.ui.d.push_alpha(born);
                // pestaña que asoma del borde de la hoja
                app.ui.d.fill4(tab, [0.0, 8.0, 8.0, 0.0], ik.accent.a(0.80 + 0.20 * hv));
                app.ui.icon(Icon::Quote, tab.x + 10.0, tab.cy(), 13.0, ik.bg.a(0.92));
                // hilo de la pestaña a la anotación si ésta bajó por otra
                if y > line_y + 2.0 && !lines.is_empty() {
                    app.ui.d.fill(rect(tab.r(), tab.cy() - 0.5, 8.0, 1.0), 0.0, th.text3.a(0.4));
                    app.ui.d.fill(rect(tab.r() + 7.5, tab.cy(), 1.0, y - line_y + 1.0), 0.0, th.text3.a(0.4));
                }
                if !lines.is_empty() {
                    if hv > 0.01 {
                        app.ui.d.shadow(card.off(0.0, 6.0), 12.0, 22.0 * hv, Color::BLACK.a(0.35 * hv));
                        app.ui.d.boxed(card, 12.0, th.raised.a(hv), 1.0, th.line.a(hv));
                    }
                    let tx = cx + 10.0;
                    app.ui.text(fonts().ui_b, 11.0, tx, y + 9.0, if c.note.is_empty() { "CITA" } else { "TU NOTA" }, th.accent.a(0.65 + 0.35 * hv));
                    for (k, l) in lines.iter().enumerate() {
                        app.ui.text(font, size, tx, y + 30.0 + lh / 2.0 + k as f32 * lh - 6.0, l, col.mix(th.text, hv * 0.6));
                    }
                }
                app.ui.d.pop_alpha();
                if over {
                    hover_any = Some((c.a, c.b));
                    app.ui.cursor = CursorIcon::Pointer;
                    if app.ui.click(idx("cm-c", c.id as usize), rect(tab.x, card.y.min(tab.y), card.r() - tab.x, card.b().max(tab.b()) - card.y.min(tab.y))) {
                        // un toque ilumina el pasaje citado
                        self.flash = Some((c.a, c.b, app.ui.time + 1.6));
                        app.ui.redraw = true;
                    }
                }
                floor = card.b() + 10.0;
            }
        }
        // al pasar por la anotación, el pasaje se ilumina tenue
        if let Some((a, b)) = hover_any {
            for p in &placed {
                for r in rects(p, &self.content, a, b) {
                    app.ui.d.fill(r.grow(1.0), 3.0, ik.accent.a(0.10));
                }
            }
        }
    }
}
