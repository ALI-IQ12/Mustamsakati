use crate::{
    enhance::{Adjust, PRESETS},
    library::Library,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub paper: usize,
    pub gap: u8,
    pub radius: u8,
    pub calibration: i8,
    #[serde(default)]
    pub fine: i8,
    pub marks: bool,
    pub edge: bool,
    pub pack: bool,
    pub landscape: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Preferences {
    pub manual_edges: bool,
    pub original: bool,
    pub steady: bool,
    pub burst: bool,
    pub defaults: Option<(Adjust, Option<u8>)>,
    pub edge: bool,
    pub separate: bool,
    pub portrait: bool,
    pub templates: BTreeMap<String, Template>,
}
pub fn size_ok([w, h]: [f32; 2]) -> bool {
    (10.0..=132.).contains(&w) && (10.0..=180.).contains(&h)
}
impl Library {
    pub fn scale_points(&self) -> i32 {
        10000 + self.calibration as i32 * 100 + self.fine as i32
    }
    pub fn inset(&self) -> f32 {
        if self.prefs.edge {
            0.
        } else {
            crate::pdf::INSET
        }
    }
    pub fn template(&self) -> Template {
        Template {
            paper: self.paper,
            gap: self.gap_steps(),
            radius: self.radius,
            calibration: self.calibration,
            fine: self.fine,
            marks: self.marks,
            edge: self.prefs.edge,
            pack: !self.prefs.separate,
            landscape: !self.prefs.portrait,
        }
    }
    pub fn use_template(&mut self, t: Template) {
        self.paper = t.paper;
        self.set_gap(t.gap);
        self.radius = t.radius;
        self.calibration = t.calibration;
        self.fine = t.fine;
        self.marks = t.marks;
        self.prefs.edge = t.edge;
        self.prefs.separate = !t.pack;
        self.prefs.portrait = !t.landscape;
        self.layout.clear();
    }
}
impl Preferences {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.templates.len() <= 64
                && self
                    .templates
                    .iter()
                    .all(|(name, t)| !name.trim().is_empty()
                        && name.chars().count() <= 48
                        && t.paper < 3
                        && t.gap <= 30
                        && t.radius <= 100
                        && (-5..=5).contains(&t.calibration)
                        && (-50..=50).contains(&t.fine)
                        && (-500..=500).contains(&(t.calibration as i32 * 100 + t.fine as i32))),
            "راجع إعدادات القوالب"
        );
        if let Some((a, h)) = self.defaults {
            ensure!(
                (a.mode as usize) < PRESETS.len()
                    && a.values.iter().all(|x| *x <= 100)
                    && h.unwrap_or_default() <= 100,
                "إعدادات تحسين غير صالحة"
            );
        }
        Ok(())
    }
}
