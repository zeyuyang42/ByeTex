//! Tells a drawing made of layout parts from text in a layout, by what the
//! page shows: parts that strokes join, or signs in shapes of their own that
//! stand in two dimensions.

use typst::introspection::{Location, Tag};
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::math::EquationElem;
use typst::visualize::{CurveItem, Geometry};

/// How far a stroke may end from what it points to, in points.
const REACH: f64 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    x: (f64, f64),
    y: (f64, f64),
}

impl Area {
    fn around(points: &[(f64, f64)]) -> Self {
        let far = f64::INFINITY;
        let mut area = Self {
            x: (far, -far),
            y: (far, -far),
        };
        for (x, y) in points {
            area.x = (area.x.0.min(*x), area.x.1.max(*x));
            area.y = (area.y.0.min(*y), area.y.1.max(*y));
        }
        area
    }

    /// The gaps between two areas across and down; zero where they overlap.
    fn gaps(&self, other: &Self) -> (f64, f64) {
        let gap = |a: (f64, f64), b: (f64, f64)| (b.0 - a.1).max(a.0 - b.1).max(0.0);
        (gap(self.x, other.x), gap(self.y, other.y))
    }

    fn holds(&self, other: &Self) -> bool {
        let within = |a: (f64, f64), b: (f64, f64)| a.0 <= b.0 + 1.0 && a.1 >= b.1 - 1.0;
        within(self.x, other.x) && within(self.y, other.y)
    }

    fn width(&self) -> f64 {
        self.x.1 - self.x.0
    }

    fn height(&self) -> f64 {
        self.y.1 - self.y.0
    }
}

/// An open stroke, from one end to the other.
struct Stroke {
    ends: [(f64, f64); 2],
    area: Area,
    bent: bool,
}

impl Stroke {
    fn straight(ends: [(f64, f64); 2]) -> Self {
        Self {
            ends,
            area: Area::around(&ends),
            bent: false,
        }
    }

    fn is_slanted(&self) -> bool {
        self.bent || self.area.width() > 2.0 && self.area.height() > 2.0
    }

    /// Whether the stroke runs into `area` at the given end.
    fn meets(&self, end: usize, area: &Area) -> bool {
        let tip = self.ends[end];
        let (dx, dy) = Area::around(&[tip]).gaps(area);
        if self.is_slanted() {
            return dx.max(dy) <= REACH;
        }
        // The thing stands ahead, not beside the line.
        let tail = self.ends[1 - end];
        match self.area.width() > self.area.height() {
            true => {
                let ahead = (area.x.0 + area.x.1) / 2.0 - tip.0;
                dx <= REACH && dy <= 3.0 && ahead * (tip.0 - tail.0) > 0.0
            }
            false => {
                let ahead = (area.y.0 + area.y.1) / 2.0 - tip.1;
                dx <= 6.0 && dy <= REACH && ahead * (tip.1 - tail.1) > 0.0
            }
        }
    }
}

#[derive(Default)]
struct Parts {
    text: Vec<(Area, f64, String)>,
    strokes: Vec<Stroke>,
    /// Closed shapes.
    shapes: Vec<Area>,
    /// Those that are no boxes: circles, triangles.
    odd: Vec<Area>,
    /// The formula that is being read: its bars join nothing.
    formula: Option<Location>,
}

impl Parts {
    fn read(&mut self, frame: &Frame, outer: Transform) {
        for (pos, item) in frame.items() {
            let ts = outer.pre_concat(Transform::translate(pos.x, pos.y));
            let at = |x: Abs, y: Abs| {
                let p = Point::new(x, y).transform(ts);
                (p.x.to_pt(), p.y.to_pt())
            };
            let zero = Abs::zero();
            match item {
                FrameItem::Group(group) => {
                    self.read(&group.frame, ts.pre_concat(group.transform));
                }
                FrameItem::Text(text) if !text.text.trim().is_empty() => {
                    let (up, down) = (text.size * -0.7, text.size * 0.2);
                    let area = Area::around(&[at(zero, up), at(text.width(), down)]);
                    self.add_text(area, text.size.to_pt(), &text.text);
                }
                FrameItem::Tag(Tag::Start(elem, _)) if elem.is::<EquationElem>() => {
                    self.formula = self.formula.or(elem.location());
                }
                FrameItem::Tag(Tag::End(at, ..)) if self.formula == Some(*at) => {
                    self.formula = None;
                }
                FrameItem::Shape(shape, _) if self.formula.is_none() => {
                    let seen = shape.fill.is_some() || shape.stroke.is_some();
                    match &shape.geometry {
                        Geometry::Line(to) if shape.stroke.is_some() => {
                            let ends = [at(zero, zero), at(to.x, to.y)];
                            self.strokes.push(Stroke::straight(ends));
                        }
                        Geometry::Rect(size) if seen => {
                            let area = Area::around(&[at(zero, zero), at(size.x, size.y)]);
                            self.shapes.push(area);
                        }
                        Geometry::Curve(curve) if seen => {
                            let mut points = vec![at(zero, zero)];
                            let mut closed = shape.fill.is_some();
                            let (mut bent, mut level, mut sloped) = (false, false, false);
                            let mut control = Vec::new();
                            for item in &curve.0 {
                                match item {
                                    CurveItem::Move(p) if points.len() == 1 => {
                                        points[0] = at(p.x, p.y);
                                    }
                                    CurveItem::Move(p) => points.push(at(p.x, p.y)),
                                    CurveItem::Line(p) => {
                                        let (from, to) = (points[points.len() - 1], at(p.x, p.y));
                                        let (dx, dy) =
                                            Area::around(&[from]).gaps(&Area::around(&[to]));
                                        level |= dx.min(dy) < 0.5;
                                        sloped |= dx.min(dy) >= 0.5;
                                        points.push(to);
                                    }
                                    CurveItem::Cubic(a, b, p) => {
                                        bent = true;
                                        control.extend([at(a.x, a.y), at(b.x, b.y)]);
                                        points.push(at(p.x, p.y));
                                    }
                                    CurveItem::Close => closed = true,
                                }
                            }
                            let ends = [points[0], points[points.len() - 1]];
                            closed |= points.len() > 2 && ends[0] == ends[1];
                            let bent = bent || points.len() > 2;
                            points.extend(control);
                            let area = Area::around(&points);
                            match closed {
                                true => self.shapes.push(area),
                                false => self.strokes.push(Stroke { ends, area, bent }),
                            }
                            if closed && (!level || sloped) {
                                self.odd.push(area);
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    /// Runs on one line are one piece.
    fn add_text(&mut self, area: Area, size: f64, text: &str) {
        if let Some((last, height, words)) = self.text.last_mut() {
            let (dx, dy) = last.gaps(&area);
            if dy == 0.0 && dx <= height.max(size) * 0.7 {
                if dx > size * 0.12 {
                    words.push(' ');
                }
                words.push_str(text);
                *last = Area::around(&[
                    (last.x.0, last.y.0),
                    (last.x.1, last.y.1),
                    (area.x.0, area.y.0),
                    (area.x.1, area.y.1),
                ]);
                *height = height.max(size);
                return;
            }
        }
        self.text.push((area, size, text.to_string()));
    }

    /// Lines of running text, or letters of panels: what must stay text.
    fn has_prose(&self) -> bool {
        let words = |t: &str| t.split_whitespace().count();
        let mut run = 0;
        let mut last: Option<&(Area, f64, String)> = None;
        for piece in &self.text {
            let (area, size, text) = piece;
            if words(text) > 8 || is_letter(text) {
                return true;
            }
            let follows = last.is_some_and(|(above, _, _)| {
                area.y.0 - above.y.1 < size * 0.9
                    && area.y.0 > above.y.0
                    && above.gaps(area).0 == 0.0
            });
            run = match (words(text) > 3, follows) {
                (true, true) => run + 1,
                (true, false) => 1,
                _ => 0,
            };
            if run > 2 {
                return true;
            }
            last = Some(piece);
        }
        false
    }
}

/// `(a) …` under a panel.
fn is_letter(text: &str) -> bool {
    let text = text.trim_start();
    let inner = text.strip_prefix('(').unwrap_or(text);
    let mut chars = inner.chars();
    chars.next().is_some_and(char::is_alphabetic) && chars.next() == Some(')')
}

fn arrow(text: &str) -> Option<bool> {
    let mut signs = text.trim().chars();
    let level = match signs.next()? {
        '→' | '←' | '↔' | '⟶' | '⟵' | '⟷' | '⇒' | '⇐' | '⇔' | '⟹' | '↦' | '⟼' | '➔' | '▶' => {
            true
        }
        '↓' | '↑' | '↕' | '⇓' | '⇑' | '▼' | '⟱' => false,
        _ => return None,
    };
    signs.next().is_none().then_some(level)
}

/// Whether the parts in `frame` make one drawing.
pub fn is_drawing(frame: &Frame) -> bool {
    let mut parts = Parts::default();
    parts.read(frame, Transform::identity());
    if parts.has_prose() {
        return false;
    }
    let framed = parts.shapes.len() > 1;
    // An arrow between boxes is a stroke like any other.
    let mut text = Vec::new();
    for (area, _, words) in &parts.text {
        match arrow(words).filter(|_| framed || parts.strokes.len() > 1) {
            Some(level) => {
                let (x, y) = ((area.x.0 + area.x.1) / 2.0, (area.y.0 + area.y.1) / 2.0);
                let ends = match level {
                    true => [(area.x.0, y), (area.x.1, y)],
                    false => [(x, area.y.0), (x, area.y.1)],
                };
                parts.strokes.push(Stroke::straight(ends));
            }
            None => text.push((*area, words.split_whitespace().count())),
        }
    }
    parts.strokes.is_empty() && are_seats(&parts.shapes, &text) || are_joined(&parts, &text)
}

/// Four or more shapes in rows and columns, with a word or two in each.
fn are_seats(shapes: &[Area], text: &[(Area, usize)]) -> bool {
    let inside = |shape: &Area| -> usize {
        let held = text.iter().filter(|(area, _)| shape.holds(area));
        held.map(|(_, words)| words).sum()
    };
    let seats: Vec<&Area> = shapes
        .iter()
        .filter(|s| (1..=3).contains(&inside(s)))
        .collect();
    let apart = |of: fn(&Area) -> f64| {
        let first = seats.first().map_or(0.0, |s| of(s));
        seats.iter().any(|s| (of(s) - first).abs() > 4.0)
    };
    let outside = text
        .iter()
        .filter(|(area, _)| !shapes.iter().any(|s| s.holds(area)));
    seats.len() >= 4 && apart(|a| a.x.0) && apart(|a| a.y.0) && outside.count() <= seats.len()
}

/// Whether strokes join nearly all the parts to one thing.
fn are_joined(parts: &Parts, text: &[(Area, usize)]) -> bool {
    let things: Vec<Area> = text
        .iter()
        .map(|(area, _)| *area)
        .chain(parts.shapes.iter().copied())
        .collect();
    let count = things.len();
    let mut groups = Groups::new(count + parts.strokes.len());
    let mut joints = 0;
    for (i, stroke) in parts.strokes.iter().enumerate() {
        let me = count + i;
        let area = stroke.area;
        let mut met = [false; 2];
        for (k, thing) in things.iter().enumerate() {
            for (end, met) in met.iter_mut().enumerate() {
                if stroke.meets(end, thing) {
                    *met = true;
                    groups.join(me, k);
                }
            }
        }
        for (j, other) in parts.strokes.iter().enumerate().filter(|(j, _)| *j != i) {
            let tips = other.ends.map(|tip| Area::around(&[tip]));
            for (end, met) in met.iter_mut().enumerate() {
                let near = |area: &Area| {
                    let (dx, dy) = Area::around(&[stroke.ends[end]]).gaps(area);
                    dx.max(dy) <= 2.0
                };
                let across =
                    !other.is_slanted() && (near(&other.area) || stroke.meets(end, &other.area));
                if tips.iter().any(near) || across {
                    *met = true;
                    groups.join(me, count + j);
                }
            }
        }
        joints += usize::from(met == [true, true]);
        // The name of an arrow stands beside it.
        for (k, thing) in things.iter().enumerate().take(text.len()) {
            let (dx, dy) = area.gaps(thing);
            if met == [true, true] && dx.max(dy) <= 8.0 {
                groups.join(me, k);
            }
        }
    }
    for (k, shape) in parts.shapes.iter().enumerate() {
        for (j, thing) in things.iter().enumerate() {
            let (dx, dy) = shape.gaps(thing);
            if j != text.len() + k && dx.max(dy) <= 6.0 {
                groups.join(text.len() + k, j);
            }
        }
    }
    // The corners of a figure have names.
    let mut named = false;
    for shape in parts.odd.iter().filter(|s| s.width() > 20.0) {
        let near = |k: &usize| {
            let (dx, dy) = shape.gaps(&things[*k]);
            dx.max(dy) <= 10.0 && !shape.holds(&things[*k])
        };
        let names: Vec<usize> = (0..text.len()).filter(near).collect();
        let me = (0..count).rev().find(|k| things[*k] == *shape);
        if let (Some(me), true) = (me, names.len() > 1) {
            named = true;
            names.into_iter().for_each(|k| groups.join(me, k));
        }
    }
    let slanted = parts.strokes.iter().any(Stroke::is_slanted);
    if joints == 0 && !slanted && !named {
        return false;
    }
    let sizes: Vec<usize> = (0..groups.0.len())
        .map(|k| groups.of(k))
        .map(|g| (0..count).filter(|k| groups.of(*k) == g).count())
        .collect();
    let largest = sizes.into_iter().max().unwrap_or(0);
    largest >= 2 && largest * 5 >= count * 4
}

struct Groups(Vec<usize>);

impl Groups {
    fn new(count: usize) -> Self {
        Self((0..count).collect())
    }

    fn of(&self, mut at: usize) -> usize {
        while self.0[at] != at {
            at = self.0[at];
        }
        at
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.of(a), self.of(b));
        self.0[a] = b;
    }
}
