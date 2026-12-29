//! Hunger, saturation and health after a bite, by the game's own rules.

/// The most there is of hunger and of saturation.
pub const FULL: u8 = 20;
/// From this much hunger on, health comes back by itself.
const HEALS_FROM: u8 = 18;
/// Tiredness that uses up a point of saturation or, when there is none, of hunger.
const TIRED: f32 = 4.0;
/// How tired it makes to get half a heart back.
const HEALING_TIRES: f32 = 6.0;

/// What eating something gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Food {
    pub nutrition: u8,
    pub saturation: f32,
    /// It can be eaten with a full hunger bar.
    pub always: bool,
    /// Half hearts that its effects heal.
    pub heals: f32,
}

/// How well fed somebody is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Belly {
    pub food: u8,
    pub saturation: f32,
    pub exhaustion: f32,
}

impl Belly {
    /// What it would be after eating this. None if they can't eat now.
    pub fn after(self, f: Food) -> Option<Belly> {
        (self.food < FULL || f.always).then(|| {
            let food = self.food.saturating_add(f.nutrition).min(FULL);
            Belly { food, saturation: (self.saturation + f.saturation).min(food as f32), ..self }
        })
    }

    /// The half hearts this gives back by itself, until hunger is too low for more.
    pub fn heals(mut self) -> f32 {
        let mut health = 0.0;
        while self.food >= HEALS_FROM {
            while self.exhaustion > TIRED {
                self.exhaustion -= TIRED;
                if self.saturation > 0.0 {
                    self.saturation = (self.saturation - 1.0).max(0.0);
                } else {
                    self.food -= 1;
                }
            }
            if self.food < HEALS_FROM {
                break;
            }
            // With a full bar and saturation left it goes fast, and takes no more than there is.
            let spent = if self.food >= FULL && self.saturation > 0.01 { self.saturation.min(HEALING_TIRES) } else { HEALING_TIRES };
            health += spent / HEALING_TIRES;
            self.exhaustion += spent;
        }
        health
    }
}

/// The half hearts that the effects of the game's own foods heal.
pub fn effects_heal(item: &str) -> f32 {
    match item {
        // (Regeneration II: half a heart every 25 ticks, for 5 and for 20 seconds.)
        "minecraft:golden_apple" => 4.0,
        "minecraft:enchanted_golden_apple" => 16.0,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BREAD: Food = Food { nutrition: 5, saturation: 6.0, always: false, heals: 0.0 };

    fn belly(food: u8, saturation: f32) -> Belly {
        Belly { food, saturation, exhaustion: 0.0 }
    }

    #[test]
    fn a_bite_fills_no_more_than_fits() {
        assert_eq!(belly(10, 0.0).after(BREAD), Some(belly(15, 6.0)));
        assert_eq!(belly(18, 17.0).after(BREAD), Some(belly(20, 20.0)));
        assert_eq!(belly(1, 0.0).after(Food { nutrition: 2, saturation: 9.0, ..BREAD }), Some(belly(3, 3.0)));
        assert_eq!(belly(20, 0.0).after(BREAD), None);
        assert!(belly(20, 0.0).after(Food { always: true, ..BREAD }).is_some());
    }

    #[test]
    fn health_comes_back_from_nine_drumsticks_on() {
        assert_eq!(belly(17, 5.0).heals(), 0.0);
        // Three points of hunger to go down to 17, half a heart for each point and a half.
        assert!((1.0..=3.0).contains(&belly(18, 0.0).heals()), "{}", belly(18, 0.0).heals());
        let full = belly(20, 20.0).heals();
        assert!((12.0..=22.0).contains(&full), "{full}");
        assert!(belly(20, 5.0).heals() < full);
    }
}
