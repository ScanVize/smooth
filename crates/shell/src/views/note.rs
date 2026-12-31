//! A notification on a card of its own, in a corner of the screen, or in a notch at the top of it.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::Color;
use smooth_core::config::Corner;
use smooth_core::i18n::{pair, tr};
use smooth_core::{rect, Rect};

const W: f32 = 360.0;
/// Where the words begin, and how wide they may be.
const X: f32 = 66.0;
const WORDS: f32 = W - X - 18.0;
const TOP: f32 = 54.0;
/// Four lines.
const MOST: f32 = 68.0;

/// What it says, and where a click on it leads.
pub fn whole(t: &Toast) -> (String, Act) {
    let act = match &t.to {
        To::Sender | To::Flash | To::Timer(_) | To::Event(_) => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::File(p) if smooth_core::downloads::starts_something(p) => Act::Reveal(p.clone()),
        To::File(p) => Act::Url(p.clone()),
        To::Update => Act::Open(What::Update),
    };
    (pair(t.note.whole_sender(), format!("{}. {}", t.note.title, t.note.body)), act)
}
/// A right click on it leads to a menu about whoever sent it, if that is not us.
pub fn about(st: &State, n: &smooth_platform::notify::Note, flash: bool) -> Option<Act> {
    (!n.aumid.is_empty()).then(|| Act::Open(What::Menu(Menu::Sender(st.sender(n), flash))))
}
/// What else can be done about it: the words on the button, what they mean, and how wide it is.
pub fn extra(sh: &Shared, t: &Toast) -> Option<(String, &'static str, Act, f32)> {
    let (label, name, act) = match &t.to {
        To::Timer(_) => (format!("+5 {}", tr("min")), tr("Five more minutes"), Act::Snooze),
        To::Event(Some(link)) => (tr("Join").into(), tr("Join"), Act::Join(link.clone())),
        _ => return None,
    };
    let w = sh.measure(&label, 13.0, 600, None).0.ceil() + 24.0;
    Some((label, name, act, w))
}
/// Who it is from, or the file or the colour it is about.
pub fn face(ui: &mut Ui, t: &Toast, r: Rect) {
    let n = &t.note;
    if let To::File(p) = &t.to {
        return ui.picture(&IconRef::File(p.clone()), r.center(32.0, 32.0));
    }
    match Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
        Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
        None => ui.p.icon(g::BELL, r, 20.0, ui.c.dim),
    }
}

pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    if st.cfg.alerts.card == Corner::Notch {
        return notch_size(st, sh);
    }
    let body = st.toast.as_ref().map_or("", |t| &t.note.body);
    let h = if body.is_empty() { 0.0 } else { sh.measure(body, 12.5, 400, Some(WORDS)).1.min(MOST).ceil() + 1.0 };
    (W, TOP + h + 14.0)
}
pub fn draw(ui: &mut Ui) {
    if ui.st.cfg.alerts.card == Corner::Notch {
        return notch(ui);
    }
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let Some(t) = &st.toast else { return };
    let n = &t.note;
    let (label, act) = whole(t);
    let s = ui.spot(a, &label, super::radius(st, &What::Note, (a.w, a.h)), act);
    s.take = super::bar::offered(st);
    s.alt = about(st, n, t.to == To::Flash).unwrap_or(Act::None);
    face(ui, t, rect(16.0, 16.0, 36.0, 36.0));
    ui.text(&n.app, rect(X, 13.0, WORDS - 58.0, 17.0), 11.5, 400, c.faint);
    ui.headline(if n.title.is_empty() { &n.app } else { &n.title }, n.source.as_deref(), rect(X, 31.0, WORDS, 20.0), 13.5);
    ui.p.text(&n.body, rect(X, TOP, WORDS, a.h - TOP - 14.0), TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.dim, wrap: true });
    if let Some((label, name, act, w)) = extra(ui.p.shared(), t) {
        ui.button(rect(a.w - w - 14.0, a.h - 42.0, w, 28.0), None, &label, Kind::Normal, act).label = name.into();
    }
    ui.icon_button(rect(a.w - 38.0, 8.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    if let To::File(p) = &t.to {
        ui.icon_button(rect(a.w - 68.0, 8.0, 28.0, 28.0), g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()));
    }
}

// The notch: one line until it is clicked, then all of it.

const SHUT: (f32, f32) = (360.0, 62.0);
const OPEN: f32 = 420.0;
/// The most of the words of an opened one, and of the picture of an opened screenshot.
const LONG: f32 = 220.0;
const TALL: f32 = 240.0;

/// The part that is beyond the edge of the screen.
fn tuck(st: &State) -> f32 {
    if crate::layout::attached(st) {
        crate::layout::TUCK
    } else {
        0.0
    }
}
/// One with a button of its own, such as a timer that is up, is open from the start.
fn opened(st: &State, sh: &Shared) -> bool {
    st.notch_open() || st.notch_shot().is_none() && st.toast.as_ref().is_some_and(|t| extra(sh, t).is_some())
}
fn preview(st: &State, id: u64) -> (f32, f32) {
    let (w, h) = st.stash.get(id).and_then(|i| i.picture).map_or((16, 9), |p| (p.w.max(1), p.h.max(1)));
    let width = OPEN - 32.0;
    let height = (width * h as f32 / w as f32).min(TALL);
    ((height * w as f32 / h as f32).min(width).round(), height.round().max(40.0))
}
fn notch_size(st: &State, sh: &Shared) -> (f32, f32) {
    let top = tuck(st);
    if !opened(st, sh) {
        return (SHUT.0, top + SHUT.1);
    }
    if let Some(s) = st.notch_shot() {
        return (OPEN, top + 50.0 + preview(st, s.id).1 + 58.0);
    }
    let body = st.toast.as_ref().map_or("", |t| &t.note.body);
    let h = if body.is_empty() { 0.0 } else { sh.measure(body, 13.0, 400, Some(OPEN - 32.0)).1.min(LONG).ceil() + 8.0 };
    (OPEN, top + 62.0 + h + 48.0)
}
fn notch(ui: &mut Ui) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let (top, open) = (tuck(st), opened(st, ui.p.shared()));
    let radius = super::radius(st, &What::Note, (a.w, a.h));
    let words = a.w - 62.0 - 44.0;
    if let Some(shot) = st.notch_shot() {
        let Some(item) = st.stash.get(shot.id) else { return };
        let path = item.face().unwrap_or_default().to_string();
        let act = if open { Act::Edit(path.clone()) } else { Act::NoteExpand };
        let s = ui.spot(a, tr("Screenshot"), radius, act);
        // Drag it anywhere, open or not.
        s.take = Some(shot.id);
        let picture = st.icon(&format!("{}{path}", crate::icons::BIG));
        let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
        if open {
            ui.text(title, rect(16.0, top + 14.0, a.w - 60.0, 20.0), 13.5, 600, c.text);
            let (w, h) = preview(st, shot.id);
            let r = rect((a.w - w) / 2.0, top + 46.0, w, h);
            match &picture {
                Some(b) => ui.p.image(b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, c.track),
            }
            ui.p.stroke(r, 12.0, 1.0, c.line);
            let mut row = rect(16.0, r.bottom() + 12.0, a.w - 32.0, 34.0);
            let keys = [(g::COPY, tr("Only copy"), Act::StashCopy(shot.id)), (g::EDIT, tr("Draw on it"), Act::Edit(path.clone())), (g::FOLDER, tr("Show in folder"), Act::Reveal(path))];
            for (glyph, label, act) in keys {
                ui.icon_button(row.cut_left(40.0).center(34.0, 34.0), glyph, label, act).tip = Some(label.into());
            }
        } else {
            let r = rect(14.0, top + 13.0, 36.0, 36.0);
            match &picture {
                Some(b) => ui.p.image(b, r, 8.0, 1.0),
                None => ui.p.fill(r, 8.0, c.track),
            }
            ui.text(title, rect(62.0, top + 11.0, words, 20.0), 13.5, 600, c.text);
            ui.text(sub, rect(62.0, top + 32.0, words, 18.0), 12.0, 400, c.dim);
        }
        ui.icon_button(rect(a.w - 38.0, top + if open { 10.0 } else { 17.0 }, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::ShotDrop);
        return;
    }
    let Some(t) = &st.toast else { return };
    let n = &t.note;
    let (label, then) = whole(t);
    let s = ui.spot(a, &label, radius, if open { then.clone() } else { Act::NoteExpand });
    s.take = super::bar::offered(st);
    s.alt = about(st, n, t.to == To::Flash).unwrap_or(Act::None);
    face(ui, t, rect(14.0, top + 13.0, 36.0, 36.0));
    let title = if n.title.is_empty() { &n.app } else { &n.title };
    ui.headline(title, n.source.as_deref(), rect(62.0, top + 11.0, words, 20.0), 13.5);
    // Whose it is, once there is room to say so. Shut it is the words.
    let under = if open || n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " · ") };
    ui.text(&under, rect(62.0, top + 32.0, words, 18.0), 12.0, 400, c.dim);
    if open {
        ui.p.text(&n.body, rect(16.0, top + 62.0, a.w - 32.0, a.h - top - 62.0 - 48.0), TextStyle { size: 13.0, weight: 400, align: Align::Left, color: c.text, wrap: true });
        let w = ui.p.measure(tr("Open"), 13.0, 600).ceil() + 32.0;
        let mut right = a.w - 14.0 - w;
        ui.button(rect(right, a.h - 42.0, w, 30.0), None, tr("Open"), Kind::Primary, then);
        if let Some((label, name, act, w)) = extra(ui.p.shared(), t) {
            right -= w + 8.0;
            ui.button(rect(right, a.h - 42.0, w, 30.0), None, &label, Kind::Normal, act).label = name.into();
        }
    }
    ui.icon_button(rect(a.w - 38.0, top + 17.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
}
