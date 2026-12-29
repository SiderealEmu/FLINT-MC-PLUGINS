use super::*;

fn buttons(f: &Form) -> &flint_plugin::ButtonForm {
    let Form::Buttons(b) = f else { panic!("not a menu") };
    b
}

fn on(p: &Panel, page: usize, edition: Edition) -> (Form, Vec<Option<Hit>>) {
    let s = sheet::lay(p, p.look.unwrap_or(&looks::NOTICE), page, edition);
    if edition == Edition::Bedrock {
        return bedrock::form(&s);
    }
    let (f, h) = java::draw(&s, "skills");
    (f, h.into_iter().map(Some).collect())
}

/// What the server would say no to.
fn check(f: &Form) {
    let b = buttons(f);
    assert!(b.buttons.len() <= 128);
    assert!(b.buttons.iter().chain([&b.title]).all(|t| t.chars().count() <= LINE && !t.trim_end_matches("...").ends_with('§')));
    assert!(b.body.chars().count() <= BODY);
    let Some(d) = &b.drawn else { return };
    assert_eq!(d.pieces.iter().filter(|p| p.text == "\n").count(), 17);
    assert!(d.pieces.len() < 4000 && d.pieces.iter().map(|p| p.text.len() + p.hint.as_ref().map_or(0, String::len)).sum::<usize>() < 65536);
    assert!(d.pieces.iter().all(|p| p.button.is_none_or(|n| (n as usize) < b.buttons.len()) && p.hint.as_ref().is_none_or(|h| h.chars().count() <= LINE)));
}

fn all(long: &str) -> Vec<Panel> {
    let card = Card::new("a:b", long).value(long).about(long).lies(0.3, -2.0).more();
    let shown = |page| Opened { card: card.clone(), give: vec![1, 64], made: true, takes: std::array::from_fn(|_| Some(card.clone())), place: Some(card.clone()), makes: vec![card.clone(); 9], note: long.into(), nth: page };
    let bodies = [
        Body::Cards(vec![Some(card.clone().bar(0.5)); CARDS]),
        Body::Wide(vec![card.clone(); 45]),
        Body::Rows(vec![card.clone(); 45]),
        Body::Text(long.into()),
        Body::Scene { name: "a".into(), words: long.into(), lessons: vec![card.clone(); 9], step: (1, 4) },
        Body::Dial(vec![card.clone(); 7]),
        Body::Book(Box::new(Book { list: vec![card.clone(); 60], page: (1, 9), search: long.into(), item: None })),
        Body::Book(Box::new(Book { list: vec![card.clone(); 60], page: (1, 9), search: String::new(), item: Some(shown((1, 3))) })),
    ];
    let looks = [&looks::NOTICE, &looks::SCROLL, &looks::STARS, &looks::LOG, &looks::CHALK, &looks::STONE, &looks::BOOK, &looks::BOOK];
    bodies
        .into_iter()
        .zip(looks)
        .map(|(body, look)| {
            let mut p = Panel::new(long, body);
            (p.right, p.note, p.heads, p.look) = (long.into(), long.into(), std::array::from_fn(|_| long.into()), Some(look));
            p.foot = vec![Some(card.clone()); FOOT];
            p.tabs = vec![card.clone(); TABS];
            p
        })
        .collect()
}

#[test]
fn the_server_takes_every_screen() {
    for long in ["§aÄ word ".repeat(700), "Short".into(), String::new()] {
        for p in all(&long) {
            for edition in [Edition::Java, Edition::Bedrock] {
                for page in 0..sheet::pages(&p, edition == Edition::Java) {
                    let (f, hits) = on(&p, page, edition);
                    check(&fitted(f.clone()));
                    assert!(hits.len() <= buttons(&f).buttons.len());
                }
            }
        }
    }
}

/// Every line of a drawn screen ends where it should, or the game would move it.
#[test]
fn all_lines_are_as_wide() {
    let moves = |c: char| match c as u32 {
        n @ 0xF000..0xF010 => 1 << (n - 0xF000),
        n @ 0xF010..0xF020 => -(1 << (n - 0xF010)),
        _ => 0,
    };
    for p in all("Some words") {
        let (f, _) = on(&p, 0, Edition::Java);
        let mut at = 0;
        for piece in &buttons(&f).drawn.as_ref().unwrap().pieces {
            if piece.text == "\n" {
                assert_eq!(at, layout::WIDE);
                at = 0;
                continue;
            }
            // (Boxes and words move the pen by what their pictures are wide: `java.rs` keeps count, and only
            // blanks are counted here.)
            let font = piece.font.as_deref().unwrap_or("");
            let small = font.starts_with("flint_panels:s");
            for c in piece.text.chars() {
                at += match moves(c) {
                    0 if c == java::CLEAR => 1,
                    0 if font.starts_with("flint_panels:look/") => java::wide_of(p.look.unwrap(), c),
                    0 if font.contains(":panel/") => 17,
                    0 => java::letter_wide(c, small),
                    by => by,
                };
            }
        }
        assert_eq!(at, layout::WIDE);
    }
}

fn panel() -> Panel {
    let mut p = Panel::new("§6SKILLS", Body::Cards(vec![Some(Card::new("skills:mining", "Mining").value("Level 7").tone(Tone::Green).bar(0.51)), None]));
    p.right = "§fPower 7".into();
    p.tabs = vec![Card::new("skills:star", "Skills")];
    p.foot = vec![None, Some(Card::new("skills:bell", "Notices").value("On"))];
    p.look = Some(&looks::STARS);
    p
}

/// A button of Bedrock's as the pack reads it: the picture, the bar, the box and the words.
fn read(text: &str) -> (String, String, String, String) {
    let (head, rest) = text.split_at(64);
    let path = (0..7).fold(head.to_string(), |t, n| t.replacen(&char::from(b'A' + n).to_string().repeat(1 << n), "", 1));
    (path, rest[..4].into(), rest[4..21].into(), rest[21..].into())
}

#[test]
fn bedrock_has_a_button_for_every_place() {
    let (f, hits) = on(&panel(), 0, Edition::Bedrock);
    let b = buttons(&f);
    assert_eq!(b.title, "flint:cards_:stars___§eSKILLS  §7Power 7");
    assert_eq!(b.buttons.len(), 32);
    let (path, bar, face, words) = read(&b.buttons[0]);
    assert_eq!((&*path, &*bar, &*face, &*words), ("flint_panels/icon/skills_mining___________", "g10_", "stars___/green___", "§fMining\n§7Level 7"));
    assert_eq!(b.buttons.iter().filter(|b| !b.is_empty()).count(), 3);
    let press = |n: usize| hits[n];
    assert_eq!([0, 1, 20, 21, 26].map(press), [Some(Hit::Press(Press::Card(0))), None, Some(Hit::Press(Press::Tab(0))), None, Some(Hit::Press(Press::Foot(1)))]);
}

#[test]
fn any_picture_can_be_on_a_card() {
    let card = |picture: &str| Some(Card::new("skills:mining", "X").picture(picture));
    let mut p = panel();
    p.body = Body::Cards(vec![card("items/apple"), card("blocks/magma|"), card(""), card("items/Apple")]);
    let (f, _) = on(&p, 0, Edition::Bedrock);
    let own = "flint_panels/icon/skills_mining___________";
    assert_eq!([0, 1, 2, 3].map(|n: usize| read(&buttons(&f).buttons[n]).0), ["items/apple", "blocks/magmaZ", own, own]);
}

#[test]
fn a_click_on_a_drawn_card_presses_it() {
    let (f, hits) = on(&panel(), 0, Edition::Java);
    let b = buttons(&f);
    assert_eq!(b.buttons, ["Mining: Level 7", "Skills", "Notices: On"]);
    assert_eq!(hits, [Press::Card(0), Press::Tab(0), Press::Foot(1)].map(|p| Some(Hit::Press(p))));
    let pressed = b.drawn.as_ref().unwrap().pieces.iter().filter(|p| p.button == Some(0)).count();
    assert_eq!(pressed, 3, "a card is on three lines");
}

#[test]
fn long_lists_and_texts_have_pages() {
    let mut p = Panel::new("T", Body::Rows((0..25).map(|n| Card::new("a:b", &format!("Row {n}"))).collect()));
    p.foot = vec![Some(Card::new("a:b", "Back"))];
    let hits = |p: &Panel, page, e| on(p, page, e).1.into_iter().flatten().collect::<Vec<_>>();
    assert_eq!((sheet::pages(&p, true), sheet::pages(&p, false)), (3, 2));
    let last = hits(&p, 2, Edition::Java);
    assert!(last.contains(&Hit::Press(Press::Card(24))) && last.contains(&Hit::Page(1)) && !last.iter().any(|h| *h == Hit::Page(3)) && last.contains(&Hit::Press(Press::Foot(0))));
    assert!(hits(&p, 0, Edition::Bedrock).contains(&Hit::Page(1)));
    p.body = Body::Text("Words to read. ".repeat(200));
    p.foot = vec![Some(Card::new("a:b", "Back")); 4];
    assert!(sheet::pages(&p, true) > 1 && sheet::pages(&p, false) == 1);
    // Its pages are turned beside the title, whatever is below.
    let last = sheet::pages(&p, true) - 1;
    assert!(hits(&p, 0, Edition::Java).contains(&Hit::Page(1)) && hits(&p, last, Edition::Java).contains(&Hit::Page(last - 1)));
    assert!([0, last].iter().all(|n| (0..3).all(|b| hits(&p, *n, Edition::Java).contains(&Hit::Press(Press::Foot(b))))));
}

#[test]
fn a_short_question_is_drawn() {
    let f = asked(&Form::confirm("Leave?", "Are you sure?", "Leave", "Stay")).unwrap();
    assert_eq!(buttons(&f).buttons, ["Leave", "Stay"]);
    check(&f);
    let menu = (0..30).fold(Form::menu("Many", ""), |f, n| f.button(&n.to_string()));
    assert!(asked(&menu).is_none() && asked(&Form::confirm("A", &"word ".repeat(300), "Y", "N")).is_none());
    let Form::Buttons(b) = bedrock::plain_form(&Form::confirm("Leave?", "Sure?", "Leave", "Stay")) else { panic!("not a menu") };
    assert!(b.title.starts_with("flint:ask___:") && b.buttons.len() == 2 && b.buttons[1].ends_with("Stay"));
}

#[test]
fn stones_lie_where_they_are() {
    let p = Panel { look: Some(&looks::STONE), ..Panel::new("T", Body::Dial(vec![Card::new("", "East").lies(0.8, 0.0), Card::new("", "Far north").lies(0.0, -9.0)])) };
    let s = sheet::lay(&p, &looks::STONE, 0, Edition::Java);
    assert_eq!(s.dots, [(0, [38, 0]), (1, [0, -47])]);
    let (f, _) = bedrock::form(&s);
    let dots: Vec<usize> = (0..24).filter(|n| !buttons(&f).buttons[s.kind.places.len() + n].is_empty()).collect();
    assert_eq!(dots, [16, 22]);
}

#[test]
fn plain_forms_are_cut_too() {
    let long = "word ".repeat(1000);
    let f = fitted(Form::menu(&long, &long).button(&long));
    check(&fitted(dress::form(&f)));
    assert_eq!(clip(&"a".repeat(256), LINE).len(), 256);
    assert_eq!(clip("ab§cdef", 6), "ab...");
}
