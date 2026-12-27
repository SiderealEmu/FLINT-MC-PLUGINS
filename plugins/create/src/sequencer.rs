//! The sequenced gearshift (`content/kinetics/transmission/sequencer`).
//!
//! It passes the turn through only while its program runs. A redstone signal starts the
//! program (once per signal); each step turns the output by an angle or a distance at a
//! speed (forwards or back, normal or doubled), waits some ticks, or waits for a redstone
//! pulse; the program stops at its end. Up to five steps, set with a form.

use crate::kinetics::{Kind, Part};
use crate::plugin::Create;
use crate::processing::{delete_thing, save_thing};
use crate::state::{self, Key};
use crate::world;
use flint_plugin::prelude::*;

/// `SequencerInstructions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    TurnAngle,
    TurnDistance,
    Delay,
    Await,
    End,
}

const STEPS: [Step; 5] = [Step::TurnAngle, Step::TurnDistance, Step::Delay, Step::Await, Step::End];
const STEP_NAMES: [&str; 5] = ["Turn by angle (degrees)", "Turn for distance (metres)", "Delay (ticks)", "Await redstone pulse", "End"];
/// `InstructionSpeedModifiers`.
const SPEEDS: [i8; 4] = [2, 1, -1, -2];
const SPEED_NAMES: [&str; 4] = [">> forwards, fast", "-> forwards", "<- back", "<< back, fast"];
const MAX_STEPS: usize = 5;

impl Step {
    /// `maxValue` and `defaultValue`.
    fn max(self) -> i32 {
        match self {
            Step::TurnAngle => 360,
            Step::TurnDistance => 128,
            Step::Delay => 600,
            _ => 0,
        }
    }
    fn default_value(self) -> i32 {
        match self {
            Step::TurnAngle => 90,
            Step::TurnDistance => 5,
            Step::Delay => 10,
            _ => 1,
        }
    }
}

/// `Instruction`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instruction {
    pub step: Step,
    pub value: i32,
    pub speed: i8,
}

impl Instruction {
    /// `getDuration`: ticks the step takes from `progress` at `speed` (-1: until a pulse).
    fn duration(&self, progress: f32, speed: f32) -> i32 {
        let speed = (speed * self.speed as f32).abs();
        let target = self.value as f32 - progress;
        match self.step {
            // Always overshoot; the step ends on its own count.
            Step::TurnAngle if speed > 0.0 => (target / (speed * 0.3)).ceil() as i32 + 2,
            Step::TurnDistance if speed > 0.0 => (target / (speed / 512.0)).ceil() as i32 + 2,
            Step::TurnAngle | Step::TurnDistance => i32::MAX,
            Step::Delay => target as i32,
            Step::Await => -1,
            Step::End => 0,
        }
    }
    /// `getTickProgress`.
    fn tick_progress(&self, speed: f32) -> f32 {
        match self.step {
            Step::TurnAngle => speed.abs() * 0.3,
            Step::TurnDistance => speed.abs() / 512.0,
            Step::Delay => 1.0,
            _ => 0.0,
        }
    }
    /// `getSpeedModifier`.
    fn modifier(&self) -> i8 {
        match self.step {
            Step::TurnAngle | Step::TurnDistance => self.speed,
            _ => 0,
        }
    }
}

/// A sequenced gearshift's program and where it is in it (`SequencedGearshiftBlockEntity`).
#[derive(Clone, Debug, PartialEq)]
pub struct Sequencer {
    pub program: Vec<Instruction>,
    /// The step running, or -1 when idle.
    pub current: i32,
    pub duration: i32,
    pub progress: f32,
    pub timer: i32,
    pub powered: bool,
    /// The block's `STATE` above 0: it ran for this signal and waits for it to go.
    pub ran: bool,
    pub last_speed: f32,
}

impl Default for Sequencer {
    /// `Instruction.createDefault`: turn 90 degrees, then end.
    fn default() -> Self {
        Sequencer {
            program: vec![Instruction { step: Step::TurnAngle, value: 90, speed: 1 }, Instruction { step: Step::End, value: 0, speed: 1 }],
            current: -1,
            duration: -1,
            progress: 0.0,
            timer: 0,
            powered: false,
            ran: false,
            last_speed: 0.0,
        }
    }
}

impl Sequencer {
    pub fn modifier(&self) -> i8 {
        if self.current < 0 {
            return 0;
        }
        self.program.get(self.current as usize).map(|i| i.modifier()).unwrap_or(0)
    }
}

fn encode(s: &Sequencer) -> String {
    let prog: Vec<String> = s.program.iter().map(|i| format!("{}:{}:{}", STEPS.iter().position(|x| *x == i.step).unwrap(), i.value, i.speed)).collect();
    format!("{}|{}|{}|{}|{}|{}|{}", prog.join(","), s.current, s.duration, s.progress, s.timer, s.powered as u8, s.ran as u8)
}

fn decode(d: &str) -> Sequencer {
    let p: Vec<&str> = d.split('|').collect();
    let mut s = Sequencer::default();
    if let Some(prog) = p.first().filter(|x| !x.is_empty()) {
        s.program = prog
            .split(',')
            .filter_map(|i| {
                let f: Vec<&str> = i.split(':').collect();
                Some(Instruction { step: *STEPS.get(f.first()?.parse::<usize>().ok()?)?, value: f.get(1)?.parse().ok()?, speed: f.get(2)?.parse().ok()? })
            })
            .collect();
    }
    let n = |i: usize| p.get(i).and_then(|x| x.parse::<f32>().ok());
    s.current = n(1).unwrap_or(-1.0) as i32;
    s.duration = n(2).unwrap_or(-1.0) as i32;
    s.progress = n(3).unwrap_or(0.0);
    s.timer = n(4).unwrap_or(0.0) as i32;
    s.powered = n(5) == Some(1.0);
    s.ran = n(6) == Some(1.0);
    s
}

pub fn load(c: &mut Create, k: Key, data: &str) {
    c.sequencers.insert(k, decode(data));
}

fn save(c: &Create, k: &Key) {
    if let Some(s) = c.sequencers.get(k) {
        save_thing(k, "sequencer", encode(s));
    }
}

/// Keeps the part's modifier (which the solver reads) in step with the program.
fn sync(c: &mut Create, k: &Key) {
    let m = c.sequencers.get(k).map(|s| s.modifier()).unwrap_or(0);
    if let Some(e) = c.parts.get_mut(k) {
        if e.st.seq_mod != m {
            e.st.seq_mod = m;
            c.dirty.insert(*k);
        }
    }
}

/// `run`: starts step `i`, or stops at the end.
fn run(c: &mut Create, k: &Key, i: i32) {
    let speed = c.theory.get(k).copied().unwrap_or(0.0);
    let s = c.sequencers.get_mut(k).unwrap();
    match s.program.get(i.max(0) as usize).filter(|_| i >= 0).copied() {
        Some(ins) if ins.step != Step::End => {
            s.current = i;
            s.duration = ins.duration(0.0, speed);
            s.progress = 0.0;
            s.timer = 0;
            s.ran = true;
        }
        _ => {
            s.current = -1;
            s.duration = -1;
            s.progress = 0.0;
            s.timer = 0;
            s.ran = s.powered;
        }
    }
    s.last_speed = speed;
    save(c, k);
    sync(c, k);
}

/// A block changed: sequenced gearshifts come and go.
pub fn block_changed(c: &mut Create, pos: BlockPos, old: &str, new: &str) {
    let k = state::key(&pos);
    let is = |s: &str| crate::blocks::parse(s).is_some_and(|p: Part| p.kind == Kind::SequencedGearshift);
    if is(old) && !is(new) {
        c.sequencers.remove(&k);
        delete_thing(&k);
    }
    if is(new) && !c.sequencers.contains_key(&k) {
        let s = Sequencer { powered: world::powered(&k), ..Sequencer::default() };
        c.sequencers.insert(k, s);
        save(c, &k);
    }
}

/// `onRedstoneUpdate`: a rising signal starts an idle program, or moves on from an await.
pub fn redstone(c: &mut Create, k: Key, powered: bool) {
    let Some(s) = c.sequencers.get_mut(&k) else { return };
    let rising = powered && !s.powered;
    s.powered = powered;
    if rising && s.current >= 0 {
        let await_step = s.program.get(s.current as usize).is_some_and(|i| i.step == Step::Await);
        if await_step {
            let next = s.current + 1;
            run(c, &k, next);
            return;
        }
    }
    let s = c.sequencers.get_mut(&k).unwrap();
    if s.current < 0 {
        if !powered {
            s.ran = false;
        } else if !s.ran && c.theory.get(&k).copied().unwrap_or(0.0) != 0.0 {
            run(c, &k, 0);
            return;
        }
    }
    save(c, &k);
}

/// `tick` and `onSpeedChanged`.
pub fn tick(c: &mut Create) {
    let keys: Vec<Key> = c.sequencers.keys().copied().collect();
    for k in keys {
        let speed = c.theory.get(&k).copied().unwrap_or(0.0);
        let s = c.sequencers.get_mut(&k).unwrap();
        if s.current < 0 {
            continue;
        }
        let ins = s.program[s.current as usize];
        if speed.abs() != s.last_speed.abs() {
            s.last_speed = speed;
            if speed == 0.0 {
                run(c, &k, -1);
                continue;
            }
            s.duration = ins.duration(s.progress, speed);
            s.timer = 0;
        }
        if s.duration < 0 {
            continue;
        }
        if s.timer < s.duration {
            s.timer += 1;
            s.progress += ins.tick_progress(speed);
            continue;
        }
        let next = s.current + 1;
        run(c, &k, next);
    }
}

pub fn form(player: &Player, s: &Sequencer) -> Result<u32, String> {
    let mut f = Form::input("Sequenced Gearshift").label("Up to five steps, run once each time it gets a redstone signal.");
    for i in 0..MAX_STEPS {
        let ins = s.program.get(i).copied().unwrap_or(Instruction { step: Step::End, value: 0, speed: 1 });
        let step = STEPS.iter().position(|x| *x == ins.step).unwrap() as u32;
        let speed = SPEEDS.iter().position(|x| *x == ins.speed).unwrap_or(1) as u32;
        f = f
            .dropdown(&format!("Step {}", i + 1), &STEP_NAMES, step)
            .slider("Amount", 0.0, 600.0, 1.0, ins.value as f32)
            .dropdown("Speed", &SPEED_NAMES, speed);
    }
    panels::show_form(player, &f.submit("Set"))
}

/// The form's answer: steps up to the first End (as Create's screen keeps them).
pub fn set_program(c: &mut Create, k: Key, values: Vec<FormValue>) {
    let vals: Vec<f64> = values
        .into_iter()
        .filter_map(|v| match v {
            FormValue::Choice(i) => Some(i as f64),
            FormValue::Number(n) => Some(n as f64),
            _ => None,
        })
        .collect();
    let mut program = Vec::new();
    for row in vals.chunks(3) {
        if row.len() < 3 {
            break;
        }
        let step = STEPS[(row[0] as usize).min(4)];
        let value = if step.max() > 0 { (row[1].round() as i32).clamp(1, step.max()) } else { step.default_value() };
        let speed = SPEEDS[(row[2] as usize).min(3)];
        program.push(Instruction { step, value, speed });
        if step == Step::End {
            break;
        }
    }
    if program.last().is_none_or(|i| i.step != Step::End) && program.len() < MAX_STEPS {
        program.push(Instruction { step: Step::End, value: 0, speed: 1 });
    }
    if let Some(s) = c.sequencers.get_mut(&k) {
        s.program = program;
    }
    run(c, &k, -1);
}

pub fn describe(c: &Create, k: &Key) -> String {
    let Some(s) = c.sequencers.get(k) else { return String::new() };
    let steps: Vec<String> = s
        .program
        .iter()
        .enumerate()
        .map(|(i, ins)| {
            let what = match ins.step {
                Step::TurnAngle => format!("{}°", ins.value),
                Step::TurnDistance => format!("{}m", ins.value),
                Step::Delay => format!("wait {}t", ins.value),
                Step::Await => "await".to_string(),
                Step::End => "end".to_string(),
            };
            let speed = if matches!(ins.step, Step::TurnAngle | Step::TurnDistance) { format!(" {}", SPEED_NAMES[SPEEDS.iter().position(|x| *x == ins.speed).unwrap_or(1)].split(' ').next().unwrap()) } else { String::new() };
            if i as i32 == s.current { format!("§a[{what}{speed}]§7") } else { format!("{what}{speed}") }
        })
        .collect();
    format!(" §7| {} §7| {}", if s.current < 0 { "idle" } else { "running" }, steps.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_and_saving() {
        let turn = Instruction { step: Step::TurnAngle, value: 90, speed: 1 };
        // 16 RPM is 4.8 degrees a tick: 19 ticks and the overshoot of 2.
        assert_eq!(turn.duration(0.0, 16.0), 21);
        assert_eq!(Instruction { speed: 2, ..turn }.duration(0.0, 16.0), 12);
        assert_eq!(Instruction { step: Step::Delay, value: 40, speed: 1 }.duration(10.0, 16.0), 30);
        let s = Sequencer { current: 0, ..Sequencer::default() };
        assert_eq!(s.modifier(), 1);
        assert_eq!(Sequencer::default().modifier(), 0);
        let back = decode(&encode(&Sequencer { current: 1, timer: 7, powered: true, ..Sequencer::default() }));
        assert_eq!((back.program.clone(), back.current, back.timer, back.powered), (Sequencer::default().program, 1, 7, true));
    }
}
