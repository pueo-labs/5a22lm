//! Off-cartridge controller adapter. Its policy receives three visible text
//! rows. No memory accessor, ROM, project files or expected captions enter it.
use crate::{emu, scene_tiles};
use std::{cell::Cell, fmt::Write, path::Path};

const HEADINGS: [&str; 3] = [
    "POSTING   LOST KETTLE",
    "POSTING   EVENING LAMP",
    "POSTING   RETURN TO MIRA",
];
const LEFT: u16 = 1 << 6;
const RIGHT: u16 = 1 << 7;
const A: u16 = 1 << 8;
const X: u16 = 1 << 9;
const B: u16 = 1;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Goal {
    Return,
    Lamp,
    KettleRumor,
    LampRumor,
    Fold,
}

pub(super) fn goal(s: &str) -> Result<Goal, String> {
    match s {
        "return-kettle" => Ok(Goal::Return),
        "read-lamp" => Ok(Goal::Lamp),
        "kettle-rumor" => Ok(Goal::KettleRumor),
        "lamp-rumor" => Ok(Goal::LampRumor),
        "fold-rumor" => Ok(Goal::Fold),
        _ => Err(
            "expected --goal return-kettle, read-lamp, kettle-rumor, lamp-rumor or fold-rumor"
                .into(),
        ),
    }
}

struct Screen {
    posting: usize,
    reply: String,
    ending: String,
}

// Decode each 8x8 tile directly from the rendered ink. Unknown glyphs are
// errors: an unrecognized glyph must never be mistaken for a readable fact.
fn read_row(frame: &emu::RgbImage, row: usize) -> Result<String, String> {
    let font = scene_tiles::lettering();
    let mut text = String::new();
    for tile in 2..30 {
        let mut rows = [0u8; 8];
        for (dy, bits) in rows.iter_mut().enumerate() {
            let at = (row * 8 + dy) * 256 + tile * 8;
            for pixel in &frame.rgb[at..at + 8] {
                *bits = (*bits << 1) | u8::from(pixel[0] > 160);
            }
        }
        let ch = if rows == [0, 0, 0, 0, 0, 0x60, 0x60, 0] {
            '.'
        } else {
            let index = font
                .iter()
                .position(|glyph| (0..8).all(|y| glyph[2 * y] == rows[y]))
                .ok_or_else(|| format!("unreadable visible glyph at row {row}, tile {tile}"))?;
            if index == 0 {
                ' '
            } else {
                char::from(b'A' + index as u8 - 1)
            }
        };
        text.push(ch);
    }
    Ok(text.trim_end().to_owned())
}

fn observe(frame: &emu::EmuFrame) -> Result<Screen, String> {
    let image = emu::crop_black(frame);
    if (image.width, image.height) != (256, 224) || image.rgb.len() != 256 * 224 {
        return Err("expected a visible 256x224 Notice Board".into());
    }
    let heading = read_row(&image, 19)?;
    let posting = HEADINGS
        .iter()
        .position(|&s| s == heading)
        .ok_or_else(|| format!("unknown visible posting {heading:?}"))?;
    Ok(Screen {
        posting,
        reply: read_row(&image, 21)?,
        ending: read_row(&image, 23)?,
    })
}

#[derive(Default, PartialEq)]
enum Rumor {
    #[default]
    Idle,
    Requested,
    Listening,
    Folding,
}

struct Player {
    goal: Goal,
    facts: [Option<String>; 3],
    rumor: Rumor,
    pending_read: Option<(usize, String)>,
    complete: bool,
}

impl Player {
    fn step(&mut self, screen: Screen) -> Result<u16, String> {
        if self.rumor != Rumor::Idle {
            return self.follow_rumor(&screen);
        }
        if let Some((target, previous)) = self.pending_read.take() {
            if screen.posting != target || screen.reply == previous || screen.reply.is_empty() {
                return Err("read did not reveal a new passage on the selected posting".into());
            }
            if screen.reply == "NO SUCH POSTING" {
                return Err(format!("posting {} refused the lookup", target + 1));
            }
            if target < 2 || self.goal != Goal::Return {
                self.facts[target] = Some(screen.reply.clone());
            } else if screen.ending.is_empty() {
                return Err("return refused by the visible ending".into());
            }
        }
        if (self.goal == Goal::Lamp && self.facts[1].is_some())
            || (self.goal == Goal::Return
                && self.facts[..2].iter().all(Option::is_some)
                && !screen.ending.is_empty())
        {
            self.complete = true;
            return Ok(0);
        }
        let live = matches!(self.goal, Goal::KettleRumor | Goal::LampRumor | Goal::Fold);
        let clue = usize::from(self.goal == Goal::LampRumor);
        let target = match self.goal {
            Goal::Lamp => 1,
            Goal::Return => self.facts[..2]
                .iter()
                .position(Option::is_none)
                .unwrap_or(2),
            Goal::KettleRumor | Goal::LampRumor | Goal::Fold => {
                if self.facts[2].is_none() {
                    2
                } else {
                    clue
                }
            }
        };
        if target == screen.posting {
            if live && self.facts[clue].is_some() && self.facts[2].is_some() {
                self.rumor = Rumor::Requested;
                return Ok(X);
            }
            self.pending_read = Some((target, screen.reply));
            Ok(A)
        } else if (screen.posting + 1) % 3 == target {
            Ok(RIGHT)
        } else {
            Ok(LEFT)
        }
    }
    fn follow_rumor(&mut self, screen: &Screen) -> Result<u16, String> {
        let lamp = self.goal == Goal::LampRumor;
        let noun = if lamp { "LAMP" } else { "KETTLE" };
        if screen.posting != usize::from(lamp) || !screen.ending.is_empty() {
            return Err("rumor changed the visible posting or ending".into());
        }
        match (&self.rumor, screen.reply.as_str()) {
            (Rumor::Requested | Rumor::Listening, "LISTENING   B TO FOLD") => {
                if self.goal == Goal::Fold {
                    self.rumor = Rumor::Folding;
                    Ok(B)
                } else {
                    self.rumor = Rumor::Listening;
                    Ok(0)
                }
            }
            (Rumor::Folding, "LISTENING   B TO FOLD") => Ok(0),
            (Rumor::Folding, "RUMOR FOLDED") => {
                self.complete = true;
                Ok(0)
            }
            (Rumor::Listening, reply)
                if matches!(
                    reply.split_whitespace().collect::<Vec<_>>().as_slice(),
                    ["I" | "WE", "SAW" | "HAD", "THE", subject, "BY", "MIRA"] if *subject == noun
                ) =>
            {
                self.complete = true;
                Ok(0)
            }
            _ => Err(format!(
                "unexpected public rumor response {:?}",
                screen.reply
            )),
        }
    }
}

pub(super) fn play(core: &Path, rom: &[u8], goal: Goal) -> Result<String, String> {
    let mut player = Player {
        goal,
        facts: [None, None, None],
        rumor: Rumor::Idle,
        pending_read: None,
        complete: false,
    };
    let mut report = String::new();
    let pulse = Cell::new((0u32, 0u16));
    let limit = if matches!(goal, Goal::KettleRumor | Goal::LampRumor) {
        24000
    } else {
        160
    };
    let mut logged_wait = false;
    emu::drive_screen_player(
        core,
        rom,
        limit,
        |frame| {
            let (start, mask) = pulse.get();
            if (start..start + 3).contains(&frame) {
                mask
            } else {
                0
            }
        },
        &mut |field, frame| {
            let screen = observe(frame)?;
            let source = screen.posting + 1;
            let passage = screen.reply.clone();
            let ending = screen.ending.clone();
            let action = player.step(screen)?;
            let button = match action {
                LEFT => "Left",
                RIGHT => "Right",
                A => "A",
                B => "B",
                X => "X",
                _ => "released",
            };
            let waiting = player.rumor == Rumor::Listening && !player.complete;
            if !waiting || !logged_wait {
                writeln!(report, "field {field} posting {source} passage {passage:?} ending {ending:?} pad {button}").unwrap();
            }
            logged_wait = waiting;
            pulse.set((field, action));
            Ok(if player.complete {
                None
            } else if waiting {
                Some(32)
            } else {
                Some(8)
            })
        },
    )?;
    for (i, fact) in player.facts.iter().enumerate() {
        if let Some(fact) = fact {
            writeln!(report, "observed passage {}: {fact}", i + 1).unwrap();
        }
    }
    Ok(report)
}
