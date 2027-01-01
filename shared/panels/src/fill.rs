//! A form to fill in, for Java players: the game's own switches and sliders cannot be drawn anew, so
//! a form that has any becomes a screen of ours with a row for each of its fields. A click changes
//! what is in it: a switch turns, a choice opens its list, a number its steps. Only a line of text
//! is still written in a dialog of the game's. The plugin hears of it once, when all is done
//! ([`crate::filled`]). Bedrock's forms take our colours, so they stay as they are.

use crate::sheet::{self, Hit};
use crate::{Body, Card, FOOT, Look, Panel, Press, Tone, dress, fitted, java};
use flint_plugin::prelude::*;
use flint_plugin::{FormField, InputForm};
use std::cell::RefCell;
use std::collections::HashMap;

/// So many choices take turns with each click; more have a list.
const TURNS: usize = 3;
/// So many numbers are shown one by one.
const NUMBERS: usize = crate::CARDS;
/// How many steps a click goes, for a number with many.
const STEPS: [i32; 3] = [100, 10, 1];

#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// All fields, on this page.
    List(usize),
    /// The choices of a field, on this page.
    Choices(usize, usize),
    Number(usize),
    /// A dialog of the game's with a line to write in.
    Words(usize),
}

struct Filling {
    /// The number the plugin knows the form by.
    first: u32,
    /// The number of what is on the screen now.
    now: u32,
    form: InputForm,
    values: Vec<FormValue>,
    at: At,
    /// The page of the list to come back to.
    page: usize,
    look: &'static Look,
    hits: Vec<Hit>,
}

/// What comes after a click.
#[derive(Debug, PartialEq)]
enum Next {
    Show,
    Done,
}

thread_local! {
    /// By the player's number.
    static OPEN: RefCell<HashMap<i32, Filling>> = RefCell::new(HashMap::new());
}

/// Shows the form as a screen of ours, if it has anything but lines of text. The number it goes by.
pub fn show(p: &Player, form: &InputForm, look: &'static Look) -> Option<Result<u32, String>> {
    let mut f = Filling::new(form, look)?;
    Some(f.show(p).map(|number| {
        (f.first, f.now) = (number, number);
        OPEN.with_borrow_mut(|open| open.insert(p.id, f));
        number
    }))
}

/// None: a click on a screen of ours, and there is more to fill in.
pub fn filled(p: &Player, form: u32, response: FormResponse) -> Option<(u32, FormResponse)> {
    let Some(mut f) = OPEN.with_borrow_mut(|open| if open.get(&p.id)?.now == form { open.remove(&p.id) } else { None }) else {
        return Some((form, response));
    };
    let next = match (f.at, response) {
        (At::Words(n), FormResponse::Values(mut v)) => {
            if let Some(FormValue::Text(t)) = v.pop() {
                f.values[n] = FormValue::Text(t);
            }
            f.at = At::List(f.page);
            Next::Show
        }
        // (Who gives up a line of text is back at the list.)
        (At::Words(_), _) => {
            f.at = At::List(f.page);
            Next::Show
        }
        (_, FormResponse::Button(n)) => match f.hits.get(n as usize) {
            Some(hit) => f.press(*hit),
            None => Next::Show,
        },
        _ => return Some((f.first, FormResponse::Closed)),
    };
    if next == Next::Done {
        return Some((f.first, FormResponse::Values(f.values)));
    }
    match f.show(p) {
        Ok(number) => {
            f.now = number;
            OPEN.with_borrow_mut(|open| open.insert(p.id, f));
            None
        }
        Err(_) => Some((f.first, FormResponse::Closed)),
    }
}

/// A number as short as it can be.
fn short(n: f32) -> String {
    let t = format!("{n:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Filling {
    fn new(form: &InputForm, look: &'static Look) -> Option<Filling> {
        if !form.fields.iter().any(|f| !matches!(f, FormField::Label(_) | FormField::Text(_))) {
            return None;
        }
        let values = form
            .fields
            .iter()
            .map(|f| match f {
                FormField::Label(_) => FormValue::Empty,
                FormField::Text(t) => FormValue::Text(t.initial.clone()),
                FormField::Toggle(t) => FormValue::Toggle(t.initial),
                FormField::Dropdown(d) => FormValue::Choice(d.initial),
                FormField::Slider(s) => FormValue::Number(s.initial),
            })
            .collect();
        Some(Filling { first: 0, now: 0, form: form.clone(), values, at: At::List(0), page: 0, look, hits: Vec::new() })
    }

    /// The words above the first field.
    fn note(&self) -> &str {
        match self.form.fields.first() {
            Some(FormField::Label(l)) => l,
            _ => "",
        }
    }

    /// The fields that have a row.
    fn rows(&self) -> Vec<usize> {
        let first = usize::from(!self.note().is_empty());
        (first..self.form.fields.len()).collect()
    }

    fn row(&self, n: usize) -> Card {
        let icon = |name: &str| format!("flint_panels:{name}");
        match (&self.form.fields[n], &self.values[n]) {
            (FormField::Toggle(t), FormValue::Toggle(on)) => {
                Card::new(&icon("power"), &t.label).tone(if *on { Tone::Green } else { Tone::Dark }).value(if *on { "§aOn" } else { "§7Off" }).about("§eClick to toggle")
            }
            (FormField::Dropdown(d), FormValue::Choice(c)) => {
                let now = d.options.get(*c as usize).map_or("", String::as_str);
                Card::new(&icon("list"), &d.label).value(now).about(&format!("§7{now}")).about(if d.options.len() > TURNS { "§eClick to select" } else { "§eClick to cycle" })
            }
            (FormField::Slider(s), FormValue::Number(now)) => {
                let now = short(*now);
                Card::new(&icon("sort"), &s.label).value(&now).about(&format!("§7Range: {} - {}", short(s.min), short(s.max))).about("§eClick to adjust")
            }
            (FormField::Text(t), FormValue::Text(now)) => {
                let card = Card::new(&icon("tag"), &t.label).about("§eClick to edit");
                if now.is_empty() { card.value(&format!("§8{}", if t.placeholder.is_empty() { "Empty" } else { &t.placeholder })) } else { card.value(now) }
            }
            (FormField::Label(l), _) => Card::new(&icon("info"), l).tone(Tone::Dark),
            _ => Card::default(),
        }
    }

    /// How many steps a slider has.
    fn steps(&self, n: usize) -> Option<(f32, f32, i32)> {
        let FormField::Slider(s) = &self.form.fields[n] else { return None };
        let step = if s.step > 0.0 { s.step } else { 1.0 };
        Some((s.min, step, ((s.max - s.min) / step).round() as i32))
    }

    fn panel(&self) -> (Panel, usize) {
        let back = || Some(Card::new("flint_panels:left", "Back"));
        match self.at {
            At::List(page) => {
                let mut p = Panel::new(&self.form.title, Body::Rows(self.rows().into_iter().map(|n| self.row(n)).collect()));
                p.note = self.note().into();
                p.foot = vec![Some(Card::new("flint_panels:star", &self.form.submit).tone(Tone::Gold))];
                (p, page)
            }
            At::Choices(n, page) => {
                let (label, options) = match &self.form.fields[n] {
                    FormField::Dropdown(d) => (d.label.as_str(), d.options.as_slice()),
                    _ => ("", &[] as &[String]),
                };
                let chosen = |i: usize| self.values[n] == FormValue::Choice(i as u32);
                let rows = options.iter().enumerate().map(|(i, o)| Card::new(if chosen(i) { "flint_panels:star" } else { "" }, o).tone(if chosen(i) { Tone::Gold } else { Tone::Grey }));
                let mut p = Panel::new(label, Body::Rows(rows.collect()));
                p.foot = vec![back()];
                (p, page)
            }
            At::Number(n) | At::Words(n) => {
                let label = match &self.form.fields[n] {
                    FormField::Slider(s) => s.label.as_str(),
                    _ => "",
                };
                let (min, step, count) = self.steps(n).unwrap_or((0.0, 1.0, 0));
                let now = if let FormValue::Number(v) = &self.values[n] { *v } else { min };
                let cards = if (count as usize) < NUMBERS {
                    let one = |i: i32| {
                        let v = min + step * i as f32;
                        Card::new("", &short(v)).tone(if (v - now).abs() < step / 2.0 { Tone::Gold } else { Tone::Grey })
                    };
                    (0..=count).map(one).collect()
                } else {
                    let by = |sign: &str, icon: &str| STEPS.iter().map(|s| Card::new(&format!("flint_panels:{icon}"), &format!("{sign}{}", short(*s as f32 * step)))).collect::<Vec<_>>();
                    let mut all = by("-", "minus");
                    all.push(Card::new("flint_panels:left", "Min").value(&short(min)));
                    all.extend(by("+", "plus"));
                    all.push(Card::new("flint_panels:right", "Max").value(&short(min + step * count as f32)));
                    all
                };
                let mut p = Panel::new(label, Body::Cards(cards.into_iter().map(Some).collect()));
                p.right = short(now);
                p.foot = vec![back()];
                (p, 0)
            }
        }
    }

    fn show(&mut self, p: &Player) -> Result<u32, String> {
        if let At::Words(n) = self.at
            && let (FormField::Text(t), FormValue::Text(now)) = (&self.form.fields[n], &self.values[n])
        {
            let mut field = t.clone();
            field.initial = now.clone();
            let form = Form::Input(InputForm { title: self.form.title.clone(), fields: vec![FormField::Text(field)], submit: "Save".into() });
            return p.show_form(&fitted(dress::form(&fitted(form)))).map_err(String::from);
        }
        let form = self.draw();
        p.show_form(&fitted(form)).map_err(String::from)
    }

    fn draw(&mut self) -> Form {
        let (panel, page) = self.panel();
        let page = page.min(sheet::pages(&panel, true) - 1);
        let (form, hits) = java::draw(&sheet::lay(&panel, self.look, page, Edition::Java), "");
        self.hits = hits;
        form
    }

    fn press(&mut self, hit: Hit) -> Next {
        match (self.at, hit) {
            (At::List(_), Hit::Page(page)) => (self.at, self.page) = (At::List(page), page),
            (At::Choices(n, _), Hit::Page(page)) => self.at = At::Choices(n, page),
            (At::List(_), Hit::Press(Press::Foot(0))) => return Next::Done,
            (_, Hit::Press(Press::Foot(n))) if n < FOOT => self.at = At::List(self.page),
            (At::List(_), Hit::Press(Press::Card(row))) => {
                let Some(n) = self.rows().get(row).copied() else { return Next::Show };
                match (&self.form.fields[n], &mut self.values[n]) {
                    (FormField::Toggle(_), FormValue::Toggle(on)) => *on = !*on,
                    (FormField::Dropdown(d), FormValue::Choice(c)) if d.options.len() <= TURNS => *c = (*c + 1) % d.options.len().max(1) as u32,
                    (FormField::Dropdown(_), FormValue::Choice(c)) => self.at = At::Choices(n, *c as usize / sheet::per_page(&Body::Rows(Vec::new()), true)),
                    (FormField::Slider(_), _) => self.at = At::Number(n),
                    (FormField::Text(_), _) => self.at = At::Words(n),
                    _ => {}
                }
            }
            (At::Choices(n, _), Hit::Press(Press::Card(c))) => {
                self.values[n] = FormValue::Choice(c as u32);
                self.at = At::List(self.page);
            }
            (At::Number(n), Hit::Press(Press::Card(c))) => {
                let (Some((min, step, count)), FormValue::Number(now)) = (self.steps(n), &self.values[n]) else { return Next::Show };
                let now = ((now - min) / step).round() as i32;
                let one_by_one = (count as usize) < NUMBERS;
                let to = match c {
                    c if one_by_one => c as i32,
                    3 => 0,
                    7 => count,
                    c if c < 3 => now - STEPS[c],
                    c => now + STEPS.get(c - 4).copied().unwrap_or(0),
                };
                self.values[n] = FormValue::Number(min + step * to.clamp(0, count) as f32);
                if one_by_one {
                    self.at = At::List(self.page);
                }
            }
            _ => {}
        }
        Next::Show
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks;

    fn of(form: Form) -> Option<Filling> {
        let Form::Input(f) = form else { panic!("no form to fill in") };
        Filling::new(&f, &looks::PLAIN)
    }

    /// Presses what says this.
    fn click(f: &mut Filling, words: &str) -> Next {
        let Form::Buttons(b) = f.draw() else { panic!("not drawn") };
        let n = b.buttons.iter().position(|t| t.starts_with(words)).unwrap_or_else(|| panic!("no {words} in {:?}", b.buttons));
        let hit = f.hits[n];
        f.press(hit)
    }

    #[test]
    fn a_form_is_filled_in_click_by_click() {
        let mut f = of(Form::input("Gearshift")
            .label("Up to five steps")
            .toggle("Show it", false)
            .dropdown("Place", &["Top", "Below"], 1)
            .dropdown("Colour", &["Red", "Green", "Blue", "White"], 0)
            .slider("Line", 1.0, 16.0, 1.0, 3.0)
            .slider("Amount", 0.0, 600.0, 0.5, 90.0)
            .text("Name", "none", "Otter")
            .submit("Set"))
        .unwrap();
        click(&mut f, "Show it: §7Off");
        click(&mut f, "Place: Below");
        click(&mut f, "Colour: Red");
        assert_eq!(f.at, At::Choices(3, 0));
        click(&mut f, "Blue");
        click(&mut f, "Line: 3");
        click(&mut f, "16");
        click(&mut f, "Amount: 90");
        for words in ["+50", "+0.5", "-5", "Max", "-50"] {
            click(&mut f, words);
        }
        click(&mut f, "Back");
        click(&mut f, "Name: Otter");
        assert_eq!(f.at, At::Words(6));
        f.at = At::List(0);
        assert_eq!(click(&mut f, "Set"), Next::Done);
        let text = FormValue::Text("Otter".into());
        assert_eq!(f.values, [FormValue::Empty, FormValue::Toggle(true), FormValue::Choice(0), FormValue::Choice(2), FormValue::Number(16.0), FormValue::Number(550.0), text]);
    }

    #[test]
    fn a_long_form_has_pages_and_comes_back_to_them() {
        let form = (0..15).fold(Form::input("Many"), |f, n| f.toggle(&format!("Switch {n}"), false));
        let mut f = of(form.submit("Save")).unwrap();
        click(&mut f, "Next");
        click(&mut f, "Switch 12");
        assert_eq!(f.values.iter().position(|v| *v == FormValue::Toggle(true)), Some(12));
        assert_eq!(f.at, At::List(1));
    }

    #[test]
    fn a_line_of_text_alone_is_the_games_own() {
        assert!(of(Form::input("Name the ship").text("Name", "", "").submit("Paint")).is_none());
    }
}
