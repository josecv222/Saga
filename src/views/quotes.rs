//! Citas y notas de un libro: una página tranquila, como un cuaderno.
//! Las citas llegan desde el lector; entre ellas se escriben notas sueltas.
//! Todo se reordena arrastrando por el asa, y una cita lleva a su pasaje.
use crate::app::{App, STRIP};
use crate::covers::Size;
use crate::db::*;
use crate::gfx::*;
use crate::icons::Icon;
use crate::text::fonts;
use crate::ui::*;
use std::collections::HashMap;
use winit::keyboard::NamedKey;
use winit::window::CursorIcon;

/// Separación entre bloques.
const GAP: f32 = 12.0;
/// Alto de la cabecera antes del primer bloque.
const HEAD: f32 = 176.0;
/// Id de la nota que se está escribiendo y aún no existe.
const NEW: i64 = -1;
// letra de cada parte, con el alto de línea del cuadro de edición
const Q_SIZE: f32 = 19.0;
const Q_LH: f32 = 30.0;
const C_SIZE: f32 = 15.0;
const N_SIZE: f32 = 16.0;

fn lh(size: f32) -> f32 {
    (size * 1.45).round()
}

struct Drag {
    id: i64,
    /// Distancia del ratón al borde de arriba del bloque.
    grab: f32,
    /// Posición del bloque en la columna.
    y: f32,
}

pub struct Quotes {
    pub book: i64,
    pub t: f32,
    pub closing: bool,
    items: Vec<Clip>,
    ys: HashMap<i64, Spring>,
    scroll: Scroll,
    drag: Option<Drag>,
    edit: Option<(i64, Edit)>,
}

impl Quotes {
    pub fn new(app: &App, book: i64) -> Quotes {
        Quotes { book, t: 0.0, closing: false, items: app.db.clips(book), ys: HashMap::new(), scroll: Scroll::default(), drag: None, edit: None }
    }

    /// Alto de un bloque con el ancho de la columna.
    fn measure(&self, app: &mut App, c: &Clip, w: f32) -> f32 {
        let editing = self.edit.as_ref().filter(|e| e.0 == c.id).map(|e| e.1.text.clone());
        if c.quote {
            let q = app.ui.t.wrap(fonts().title_i, Q_SIZE, &c.text, w - 150.0, 0).len().max(1) as f32;
            let note = editing.as_deref().unwrap_or(&c.note);
            let mut h = 22.0 + q * Q_LH;
            if editing.is_some() || !note.is_empty() {
                let n = app.ui.t.wrap(fonts().ui, C_SIZE, note, w - 76.0, 0).len().max(if editing.is_some() { 2 } else { 1 }) as f32;
                h += 14.0 + n * lh(C_SIZE) + if editing.is_some() { 16.0 } else { 0.0 };
            }
            h + 16.0 + 18.0 + 20.0
        } else {
            let text = editing.as_deref().unwrap_or(&c.note);
            let n = app.ui.t.wrap(fonts().ui, N_SIZE, text, w - 40.0, 0).len().max(if editing.is_some() { 2 } else { 1 }) as f32;
            28.0 + n * lh(N_SIZE)
        }
    }

    fn start_edit(&mut self, app: &mut App, cid: i64, text: &str) {
        self.commit(app);
        self.edit = Some((cid, Edit::new(text)));
        app.ui.focus = Some(idx("qed", cid as usize));
        app.ui.redraw = true;
    }

    /// Guarda lo que se estaba escribiendo. Una nota vacía desaparece.
    fn commit(&mut self, app: &mut App) {
        let Some((cid, ed)) = self.edit.take() else { return };
        if app.ui.focus == Some(idx("qed", cid as usize)) {
            app.ui.focus = None;
        }
        let text = ed.text.trim().to_string();
        if cid == NEW {
            if !text.is_empty() {
                let mut c = Clip { book: self.book, quote: false, note: text, ..Default::default() };
                app.db.save_clip(&mut c);
                *app.clip_n.entry(self.book).or_default() += 1;
                // la nota nueva sigue en su sitio, sin volver a aparecer
                if let Some(s) = self.ys.remove(&NEW) {
                    self.ys.insert(c.id, s);
                }
                app.ui.set_anim(idx("qin", c.id as usize), 1.0);
                self.items.push(c);
            }
        } else if let Some(i) = self.items.iter().position(|c| c.id == cid) {
            if !self.items[i].quote && text.is_empty() {
                self.remove(app, cid);
            } else if self.items[i].note != text {
                self.items[i].note = text;
                app.db.save_clip(&mut self.items[i]);
            }
        }
    }

    fn remove(&mut self, app: &mut App, cid: i64) {
        self.items.retain(|c| c.id != cid);
        app.db.delete_clip(cid);
        if let Some(n) = app.clip_n.get_mut(&self.book) {
            *n = n.saturating_sub(1);
        }
    }

    /// Devuelve false cuando termina de cerrarse.
    pub fn frame(&mut self, app: &mut App) -> bool {
        let open = !self.closing;
        let t = app.ui.tween(&mut self.t, open, if open { 0.34 } else { 0.24 });
        if self.closing && t <= 0.0 {
            return false;
        }
        let Some(bi) = app.index.get(&self.book).copied() else { return false };
        let th = app.ui.th;
        let e = if open { ease_out(t) } else { ease_io(t) };
        let full = app.ui.full();
        let was = app.ui.enabled;
        app.ui.enabled = was && open;
        let dt = app.ui.dt;

        // fondo: el de la ficha, con la portada aún más velada
        app.ui.d.push_alpha(e);
        app.ui.d.fill(full, 0.0, th.bg.a(if th.dark { 0.99 } else { 0.98 }));
        let time = app.ui.time;
        if let Some((tex, a)) = app.covers.get(&app.jobs, &app.books[bi], Size::Back, time) {
            let k = full.w / full.h;
            let ta = 1.6;
            let uv = if k > ta { let z = ta / k; [0.0, (1.0 - z) / 2.0, 1.0, (1.0 + z) / 2.0] } else { let z = k / ta; [(1.0 - z) / 2.0, 0.0, (1.0 + z) / 2.0, 1.0] };
            app.ui.d.backdrop(tex, full, uv, th.bg, 0.85, th.glow * 0.55, a * 0.65);
        }
        app.ui.d.pop_alpha();
        app.ui.d.push_alpha(smooth((t - 0.08) / 0.92));

        // columna
        let view = rect(0.0, STRIP, full.w, full.h - STRIP);
        let cw = (full.w - 220.0).clamp(320.0, 760.0);
        let x0 = ((full.w - cw) / 2.0).round();

        // lo que se ve: las guardadas y, al final, la nota que se empieza
        let mut list: Vec<Clip> = self.items.clone();
        if self.edit.as_ref().is_some_and(|e| e.0 == NEW) {
            list.push(Clip { id: NEW, book: self.book, ..Default::default() });
        }
        let hs: Vec<f32> = list.iter().map(|c| self.measure(app, c, cw)).collect();

        // orden en pantalla: con un bloque en la mano, los demás le hacen hueco
        let mut order: Vec<usize> = (0..list.len()).collect();
        if let Some(d) = &self.drag {
            if let Some(di) = list.iter().position(|c| c.id == d.id) {
                order.retain(|i| *i != di);
                let mut y = 0.0;
                let mut ins = order.len();
                for (k, i) in order.iter().enumerate() {
                    if d.y + hs[di] / 2.0 < y + hs[*i] / 2.0 {
                        ins = k;
                        break;
                    }
                    y += hs[*i] + GAP;
                }
                order.insert(ins, di);
            }
        }
        let mut target = vec![0.0; list.len()];
        let mut y = 0.0;
        for i in &order {
            target[*i] = y;
            y += hs[*i] + GAP;
        }
        let total = y;
        let content = HEAD + total + 80.0 + if list.is_empty() { 150.0 } else { 0.0 } + 120.0;
        let sy = app.ui.scroll(id("qs"), &mut self.scroll, view, content);
        let top = view.y - sy + 30.0 + (1.0 - e) * 26.0;
        let btop = top + HEAD;
        app.ui.clip(view, 0.0);

        // cabecera
        let b = app.books[bi].clone();
        let nq = self.items.iter().filter(|c| c.quote).count();
        let nn = self.items.len() - nq;
        app.ui.icon(Icon::Quote, x0 + 16.0, top + 44.0, 30.0, th.accent);
        app.ui.text(fonts().title, 40.0, x0 + 46.0, top + 44.0, "Citas y notas", th.text);
        let sub = app.ui.t.fit(fonts().title_i, 19.0, &format!("{}  ·  {}", b.title, b.author_line()), cw);
        app.ui.text(fonts().title_i, 19.0, x0, top + 94.0, &sub, th.text2);
        let count = match (nq, nn) {
            (0, 0) => "Vacía por ahora".to_string(),
            _ => format!("{} {}  ·  {} {}", nq, if nq == 1 { "cita" } else { "citas" }, nn, if nn == 1 { "nota" } else { "notas" }),
        };
        app.ui.text(fonts().ui, 13.0, x0, top + 124.0, &count, th.text3);
        app.ui.d.fill(rect(x0, top + HEAD - 26.0, cw, 1.0), 0.0, th.line);

        // bloques: primero los quietos, el de la mano encima
        let mouse = app.ui.input.pos;
        let dragging = self.drag.as_ref().map(|d| d.id);
        let mut jump: Option<(i64, i64)> = None;
        let mut edit_req: Option<(i64, String)> = None;
        let mut del: Option<i64> = None;
        let mut over_edit = false;
        let mut draw_order: Vec<usize> = order.iter().copied().filter(|i| Some(list[*i].id) != dragging).collect();
        draw_order.extend(order.iter().copied().filter(|i| Some(list[*i].id) == dragging));
        for i in draw_order {
            let c = &list[i];
            let h = hs[i];
            let held = Some(c.id) == dragging;
            let hold_y = self.drag.as_ref().map_or(target[i], |d| d.y);
            let sx = {
                let s = self.ys.entry(c.id).or_insert_with(|| Spring::at(target[i]));
                if held {
                    *s = Spring::at(hold_y);
                } else if s.step(target[i], 17.0, dt, 0.2) {
                    app.ui.redraw = true;
                }
                s.x
            };
            let born = app.ui.anim_from(idx("qin", c.id as usize), 0.0, 1.0, 9.0);
            let y = btop + sx + (1.0 - born) * 12.0;
            if y > view.b() + 20.0 || y + h < view.y - 20.0 {
                continue;
            }
            let br = rect(x0, y, cw, h);
            let editing = self.edit.as_ref().is_some_and(|e| e.0 == c.id);
            let zone = rect(x0 - 48.0, y - GAP / 2.0, cw + 48.0, h + GAP);
            let hover = (dragging.is_none() && app.ui.over(zone)) || held;
            let hv = app.ui.anim(idx("qhv", c.id as usize), hover as i32 as f32, 14.0);
            let lift = app.ui.anim(idx("qlift", c.id as usize), held as i32 as f32, 16.0);
            app.ui.d.push_alpha(born);
            if lift > 0.01 {
                app.ui.d.shadow(br.off(0.0, 10.0 * lift), 16.0, 34.0 * lift, Color::BLACK.a(0.38 * lift));
                app.ui.d.fill(br, 16.0, th.raised.a(lift));
            }

            // asa para arrastrar
            let hr = rect(x0 - 40.0, y + 10.0, 26.0, (h - 20.0).clamp(30.0, 44.0));
            let on_handle = app.ui.over(hr);
            let ha = hv.max(lift);
            if ha > 0.01 {
                if on_handle || held {
                    app.ui.d.fill(hr, 8.0, th.text.a(0.07 * ha));
                }
                let gc = th.text3.a(ha);
                for row in 0..3 {
                    for col in 0..2 {
                        let (gx, gy) = (hr.cx() - 3.5 + col as f32 * 7.0, hr.cy() - 7.0 + row as f32 * 7.0);
                        app.ui.d.fill(rect(gx - 1.6, gy - 1.6, 3.2, 3.2), 1.6, gc);
                    }
                }
            }
            if on_handle && dragging.is_none() {
                app.ui.cursor = CursorIcon::Grab;
            }
            if app.ui.drag(idx("qh", c.id as usize), hr) && self.drag.is_none() && !editing && c.id != NEW {
                self.drag = Some(Drag { id: c.id, grab: mouse.1 - y, y: sx });
            }
            if held {
                app.ui.cursor = CursorIcon::Grabbing;
            }

            // botones al pasar
            let mut tools_hit = false;
            if hv > 0.01 && !editing && c.id != NEW && !held {
                app.ui.d.push_alpha(hv);
                let tr = rect(br.r() - 46.0, y + 10.0, 34.0, 34.0);
                tools_hit |= app.ui.over(tr);
                if app.ui.icon_btn(idx("qdel", c.id as usize), tr, Icon::Trash, if c.quote { "Eliminar cita" } else { "Eliminar nota" }, false) {
                    del = Some(c.id);
                }
                if c.quote {
                    let pr = rect(br.r() - 84.0, y + 10.0, 34.0, 34.0);
                    tools_hit |= app.ui.over(pr);
                    if app.ui.icon_btn(idx("qpen", c.id as usize), pr, Icon::Pencil, if c.note.is_empty() { "Añadir comentario" } else { "Editar comentario" }, false) {
                        edit_req = Some((c.id, c.note.clone()));
                    }
                }
                app.ui.d.pop_alpha();
            }

            if c.quote {
                app.ui.d.fill(br, 16.0, th.text.a((0.035 + 0.025 * hv) * (1.0 - lift)));
                let mut cy = y + 22.0;
                let lines = app.ui.t.wrap(fonts().title_i, Q_SIZE, &c.text, cw - 150.0, 0);
                let qh = lines.len().max(1) as f32 * Q_LH;
                app.ui.d.fill(rect(x0 + 24.0, cy + 2.0, 3.0, qh - 4.0), 1.5, th.accent.a(0.85));
                for (k, l) in lines.iter().enumerate() {
                    app.ui.text(fonts().title_i, Q_SIZE, x0 + 44.0, cy + Q_LH / 2.0 + k as f32 * Q_LH, l, th.text);
                }
                cy += qh;
                let cl = lh(C_SIZE);
                if editing {
                    cy += 14.0;
                    let n = app.ui.t.wrap(fonts().ui, C_SIZE, &self.edit.as_ref().unwrap().1.text, cw - 76.0, 0).len().max(2) as f32;
                    let er = rect(x0 + 44.0, cy + 8.0, cw - 76.0, n * cl);
                    app.ui.d.boxed(er.grow(8.0).off(0.0, 0.0), 10.0, th.text.a(0.05), 1.0, th.accent.a(0.5));
                    if let Some((_, ed)) = self.edit.as_mut() {
                        if ed.text.is_empty() {
                            app.ui.text(fonts().ui, C_SIZE, er.x, er.y + cl / 2.0, "Añade un comentario…", th.text3);
                        }
                        app.ui.edit(idx("qed", c.id as usize), er, ed, true, fonts().ui, C_SIZE, th.text, th.accent);
                    }
                    over_edit |= app.ui.over(br);
                    cy += n * cl + 16.0;
                } else if !c.note.is_empty() {
                    cy += 14.0;
                    for l in app.ui.t.wrap(fonts().ui, C_SIZE, &c.note, cw - 76.0, 0) {
                        app.ui.text(fonts().ui, C_SIZE, x0 + 44.0, cy + cl / 2.0, &l, th.text2);
                        cy += cl;
                    }
                }
                // de dónde viene, y a dónde lleva
                cy += 16.0;
                let when = super::sheet::date(c.created);
                let foot = if c.place.is_empty() { when } else { format!("{}  ·  {}", c.place, when) };
                let go = app.ui.anim(idx("qgo", c.id as usize), (hover && !editing && !tools_hit && !held) as i32 as f32, 14.0);
                let fw = cw - 76.0 - 130.0 * go;
                app.ui.text_fit(fonts().ui, 12.5, x0 + 44.0, cy + 9.0, &foot, fw, th.text3);
                if go > 0.01 {
                    let gx = br.r() - 28.0 + (1.0 - go) * 8.0;
                    app.ui.text_r(fonts().ui_m, 12.5, gx - 18.0, cy + 9.0, "Ir al pasaje", th.accent.a(go));
                    app.ui.icon(Icon::Right, gx - 6.0, cy + 9.0, 14.0, th.accent.a(go));
                }
                if hover && !editing && !tools_hit && !held && !on_handle {
                    app.ui.cursor = CursorIcon::Pointer;
                }
                if !editing && !tools_hit && !on_handle && dragging.is_none() && app.ui.click(idx("qb", c.id as usize), br) {
                    jump = Some((c.a, c.b));
                }
            } else {
                let nl = lh(N_SIZE);
                if editing {
                    app.ui.d.boxed(br, 12.0, th.text.a(0.045), 1.0, th.accent.a(0.5));
                    let n = app.ui.t.wrap(fonts().ui, N_SIZE, &self.edit.as_ref().unwrap().1.text, cw - 40.0, 0).len().max(2) as f32;
                    let er = rect(x0 + 20.0, y + 14.0, cw - 40.0, n * nl);
                    if let Some((_, ed)) = self.edit.as_mut() {
                        if ed.text.is_empty() {
                            app.ui.text(fonts().ui, N_SIZE, er.x, er.y + nl / 2.0, "Escribe una nota…", th.text3);
                        }
                        app.ui.edit(idx("qed", c.id as usize), er, ed, true, fonts().ui, N_SIZE, th.text, th.accent);
                    }
                    over_edit |= app.ui.over(br);
                } else {
                    app.ui.d.fill(br, 12.0, th.text.a(0.03 * hv * (1.0 - lift)));
                    for (k, l) in app.ui.t.wrap(fonts().ui, N_SIZE, &c.note, cw - 40.0, 0).iter().enumerate() {
                        app.ui.text(fonts().ui, N_SIZE, x0 + 20.0, y + 14.0 + nl / 2.0 + k as f32 * nl, l, th.text);
                    }
                    if hover && !tools_hit && !on_handle && !held {
                        app.ui.cursor = CursorIcon::Text;
                    }
                    if !tools_hit && !on_handle && dragging.is_none() && app.ui.click(idx("qb", c.id as usize), br) {
                        edit_req = Some((c.id, c.note.clone()));
                    }
                }
            }
            app.ui.d.pop_alpha();
        }

        // añadir nota
        let mut add = false;
        let ay = btop + total + if list.is_empty() { 150.0 } else { 0.0 };
        if list.is_empty() {
            let cx = x0 + cw / 2.0;
            app.ui.icon(Icon::Quote, cx, btop + 22.0, 34.0, th.text3.a(0.8));
            app.ui.text_c(fonts().title, 22.0, cx, btop + 66.0, "Todavía no hay citas", th.text);
            app.ui.text_c(fonts().ui, 14.5, cx, btop + 98.0, "Mientras lees, selecciona un pasaje, haz clic derecho y elige «Citar selección».", th.text2);
            app.ui.text_c(fonts().ui, 14.5, cx, btop + 120.0, "Entre las citas puedes escribir tus propias notas.", th.text2);
        }
        if !self.edit.as_ref().is_some_and(|e| e.0 == NEW) && self.drag.is_none() {
            let ar = rect(x0, ay, cw, 46.0);
            let ov = app.ui.over(ar);
            let g = app.ui.anim(id("q-add"), ov as i32 as f32, 14.0);
            app.ui.d.fill(ar, 12.0, th.text.a(0.04 * g));
            let col = th.text3.mix(th.text2, g);
            app.ui.icon(Icon::Plus, x0 + 26.0, ar.cy(), 17.0, col);
            app.ui.text(fonts().ui, 15.0, x0 + 46.0, ar.cy(), "Añadir nota", col);
            if ov {
                app.ui.cursor = CursorIcon::Pointer;
            }
            if app.ui.click(id("q-add"), ar) {
                add = true;
            }
        }
        app.ui.unclip();

        // volver
        if app.ui.icon_btn(id("q-x"), rect(24.0, STRIP + 10.0, 42.0, 42.0), Icon::Left, "Volver a la ficha", false) {
            self.commit(app);
            self.closing = true;
        }
        app.ui.d.pop_alpha();

        // arrastre: sigue al ratón y, al soltar, se queda en su hueco
        if let Some(d) = self.drag.as_mut() {
            d.y = mouse.1 - d.grab - btop;
            let edge = 70.0;
            if mouse.1 < view.y + edge {
                self.scroll.target -= (view.y + edge - mouse.1) * 9.0 * dt;
            } else if mouse.1 > view.b() - edge {
                self.scroll.target += (mouse.1 - (view.b() - edge)) * 9.0 * dt;
            }
            app.ui.redraw = true;
            if !app.ui.input.down {
                let ids: Vec<i64> = order.iter().map(|i| list[*i].id).filter(|i| *i != NEW).collect();
                let mut sorted = Vec::with_capacity(self.items.len());
                for (k, cid) in ids.iter().enumerate() {
                    if let Some(mut c) = self.items.iter().find(|c| c.id == *cid).cloned() {
                        c.ord = k as f64 + 1.0;
                        sorted.push(c);
                    }
                }
                if sorted.len() == self.items.len() {
                    self.items = sorted;
                    app.db.order_clips(&ids);
                }
                self.drag = None;
            }
        }

        // lo pedido en este cuadro
        if let Some(cid) = del {
            self.remove(app, cid);
            app.ui.toast("Eliminada");
        }
        if let Some((cid, text)) = edit_req {
            self.start_edit(app, cid, &text);
        } else if add {
            self.commit(app);
            self.edit = Some((NEW, Edit::default()));
            app.ui.focus = Some(idx("qed", NEW as usize));
        } else if self.edit.is_some() {
            let enter = app.ui.ctrl_key(NamedKey::Enter);
            let esc = app.ui.key(NamedKey::Escape);
            let away = app.ui.enabled && app.ui.input.pressed && !over_edit;
            if enter || esc || away {
                self.commit(app);
            }
        } else if open && app.ui.enabled && (app.ui.key(NamedKey::Escape) || app.ui.input.back) {
            self.closing = true;
        }
        if let Some((a, b)) = jump {
            self.commit(app);
            self.closing = true;
            app.open_book_range(self.book, a, b);
        }
        app.ui.enabled = was;
        app.ui.redraw |= self.closing || self.t < 1.0;
        true
    }
}

