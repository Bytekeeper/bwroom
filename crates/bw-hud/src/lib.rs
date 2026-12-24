//! Player information drawn with egui, shared by the viewer and the replay streamer.
use bw_render::Graphics;
use bw_sim::state::Sim;
use bw_types::ids::UnitTypeId;

/// `game/icons.grp` frames: minerals, then gas and supply in the order of the races.
const MINERAL_ICON: usize = 0;
const GAS_ICONS: usize = 1;
const SUPPLY_ICONS: usize = 4;
const ICON_COUNT: usize = 7;

pub const WORKERS: [UnitTypeId; 3] = [
    UnitTypeId::ZergDrone,
    UnitTypeId::TerranSCV,
    UnitTypeId::ProtossProbe,
];

/// Pictures of the game's files. Each can be missing if the files don't have it.
pub struct Icons {
    /// By the number that unit types, tech and upgrades name.
    pub commands: Vec<Option<egui::TextureHandle>>,
    pub resources: Vec<Option<egui::TextureHandle>>,
    /// Per player, in that player's colour and race.
    pub workers: Vec<Option<egui::TextureHandle>>,
}

impl Icons {
    pub fn new(ctx: &egui::Context, sim: &Sim, gfx: &Graphics) -> Icons {
        let texture = |name: String, width: usize, height: usize, rgba: &[u8]| {
            let image = egui::ColorImage::from_rgba_unmultiplied([width, height], rgba);
            ctx.load_texture(name, image, egui::TextureOptions::NEAREST)
        };
        let resources = (0..ICON_COUNT)
            .map(|i| {
                let rgba = gfx.icon_rgba(i)?;
                let size = bw_render::ICON_SIZE;
                Some(texture(format!("icon {i}"), size, size, &rgba))
            })
            .collect();
        let workers = (0..8)
            .map(|p| {
                let player = &sim.players[p];
                let worker = WORKERS[(player.race as usize).min(2)];
                let (w, h, rgba) = gfx.unit_rgba(sim, worker, player.color as usize)?;
                Some(texture(format!("worker {p}"), w, h, &rgba))
            })
            .collect();
        let [width, height] = bw_render::COMMAND_ICON_SIZE;
        let commands = (0..gfx.command_icons.grp.frames.len())
            .map(|i| {
                let rgba = gfx.command_icon_rgba(i)?;
                Some(texture(format!("command {i}"), width, height, &rgba))
            })
            .collect();
        Icons {
            commands,
            resources,
            workers,
        }
    }
}

/// The game's text table, which holds unit, upgrade and research names.
pub struct Text {
    stat_txt: Vec<u8>,
}

impl Text {
    pub fn new(files: &bw_formats::game_data::DataFiles) -> Text {
        Text {
            stat_txt: files.read("rez/stat_txt.tbl").unwrap_or_default(),
        }
    }

    /// A string without its colour and hotkey codes; `index` counts from 1.
    pub fn get(&self, index: i32, fallback: impl FnOnce() -> String) -> String {
        let s = bw_formats::game_data::tbl_string(&self.stat_txt, index.max(1) as usize)
            .unwrap_or_default();
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        if s.is_empty() { fallback() } else { s }
    }

    pub fn unit_name(&self, ut: UnitTypeId) -> String {
        self.get(ut as i32 + 1, || format!("{ut:?}"))
    }
}

/// A unit, upgrade or research a player has under way.
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Production {
    pub name: String,
    /// Index into [`Icons::commands`].
    pub icon: usize,
    /// The level being upgraded to, for upgrades with more than one level.
    pub level: Option<i32>,
    pub percent: i32,
    pub frames_left: i32,
}

/// Everything player `p` builds, upgrades or researches right now.
pub fn in_production(sim: &Sim, text: &Text, p: usize) -> Vec<Production> {
    let mut found = Vec::new();
    for u in sim.player_units[p].to_vec(&sim.player_unit_links) {
        let unit = &sim.units[u];
        let ut = unit.unit_type;
        if sim.ut_turret(ut) {
            continue;
        }
        let made = if sim.unit_is_egg(ut) {
            unit.build_queue.first().copied()
        } else if !sim.u_completed(u) {
            Some(ut)
        } else {
            None
        };
        if let Some(made) = made {
            let total = sim.unit_types[made as usize].build_time.max(1);
            let left = unit.remaining_build_time;
            found.push(Production {
                name: text.unit_name(made),
                icon: made as usize,
                level: None,
                percent: (100 - left * 100 / total).clamp(0, 100),
                frames_left: left,
            });
        }
        if let Some(tech) = unit.building_researching_type {
            let t = &sim.tech_types[tech as usize];
            let left = unit.building_upgrade_research_time;
            found.push(Production {
                name: text.get(t.label, || format!("{tech:?}")),
                icon: t.icon as usize,
                level: None,
                percent: 100 - left * 100 / t.research_time.max(1),
                frames_left: left,
            });
        }
        if let Some(upgrade) = unit.building_upgrading_type {
            let t = &sim.upgrade_types[upgrade as usize];
            let level = unit.building_upgrading_level;
            let total = (t.time_cost_base + t.time_cost_factor * (level - 1)).max(1);
            let left = unit.building_upgrade_research_time;
            found.push(Production {
                name: text.get(t.label, || format!("{upgrade:?}")),
                icon: t.icon as usize,
                level: (t.max_level > 1).then_some(level),
                percent: 100 - left * 100 / total,
                frames_left: left,
            });
        }
    }
    found
}

/// Remastered writes names in UTF-8; classic games wrote them in the system's code page, which
/// for nearly all non-English replays is Korean.
pub fn decode_name(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::EUC_KR.decode(bytes).0.into_owned(),
    }
}

/// The player's colour, brightened where needed to stay readable on a dark background.
pub fn player_color(sim: &Sim, gfx: &Graphics, p: usize) -> egui::Color32 {
    let palette_index = gfx.player_colors[sim.players[p].color as usize % 16][0] as usize;
    let rgb = &gfx.palette[4 * palette_index..4 * palette_index + 3];
    readable(rgb[0], rgb[1], rgb[2])
}

/// Mixes a dark colour with white until its brightness reaches `MIN_LUMA`.
fn readable(r: u8, g: u8, b: u8) -> egui::Color32 {
    const MIN_LUMA: f32 = 120.0;
    let luma = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
    if luma >= MIN_LUMA {
        return egui::Color32::from_rgb(r, g, b);
    }
    let t = (MIN_LUMA - luma) / (255.0 - luma);
    let mix = |c: u8| (c as f32 + (255.0 - c as f32) * t).round() as u8;
    egui::Color32::from_rgb(mix(r), mix(g), mix(b))
}

/// The game's picture at the height of a line of text, or `fallback` if the files lack it.
pub fn bar_icon(ui: &mut egui::Ui, texture: &Option<egui::TextureHandle>, fallback: &str) {
    match texture {
        Some(t) => {
            let size = t.size_vec2();
            let height = 16.0;
            ui.add(egui::Image::new((
                t.id(),
                egui::vec2(size.x * height / size.y, height),
            )))
            .on_hover_text(fallback);
        }
        None => {
            ui.small(fallback);
        }
    }
}

/// The grid cells of one player row: name, minerals, gas, workers, supply, and APM if given.
pub fn player_cells(
    ui: &mut egui::Ui,
    sim: &Sim,
    gfx: &Graphics,
    icons: &Icons,
    p: usize,
    name: &str,
    apm: Option<u32>,
) {
    let race = (sim.players[p].race as usize).min(2);
    // Padded to the widest value a game reaches, so that the bar keeps its width as numbers grow.
    let number = |ui: &mut egui::Ui, text: String, width: usize| {
        ui.label(egui::RichText::new(format!("{text:>width$}")).monospace());
    };
    ui.label(
        egui::RichText::new(name)
            .strong()
            .color(player_color(sim, gfx, p)),
    );
    ui.horizontal(|ui| {
        bar_icon(ui, &icons.resources[MINERAL_ICON], "minerals");
        number(ui, sim.current_minerals[p].to_string(), 5);
    });
    ui.horizontal(|ui| {
        bar_icon(ui, &icons.resources[GAS_ICONS + race], "gas");
        number(ui, sim.current_gas[p].to_string(), 5);
    });
    let workers = sim.player_units[p]
        .to_vec(&sim.player_unit_links)
        .into_iter()
        .filter(|&u| sim.u_completed(u) && sim.ut_worker(sim.units[u].unit_type))
        .count();
    ui.horizontal(|ui| {
        bar_icon(ui, &icons.workers[p], "workers");
        number(ui, workers.to_string(), 3);
    });
    ui.horizontal(|ui| {
        // A player can hold supply of other races, for example after mind control.
        for r in 0..3 {
            if r == race || sim.supply_used[p][r].0 > 0 || sim.supply_available[p][r].0 > 0 {
                bar_icon(ui, &icons.resources[SUPPLY_ICONS + r], "supply");
                // Supply is counted in halves, as zerglings take half a unit.
                let used = sim.supply_used[p][r].0 / 2;
                let available = (sim.supply_available[p][r].0 / 2).min(200);
                number(ui, format!("{used:>3} / {available:>3}"), 9);
            }
        }
    });
    if let Some(apm) = apm {
        ui.horizontal(|ui| {
            ui.small("APM");
            number(ui, apm.to_string(), 4);
        })
        .response
        .on_hover_text("commands per minute over the last 10 seconds");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_colours_are_brightened_and_bright_ones_kept() {
        assert_eq!(readable(250, 250, 50), egui::Color32::from_rgb(250, 250, 50));
        let red = readable(160, 20, 20);
        let luma = 0.2126 * red.r() as f32 + 0.7152 * red.g() as f32 + 0.0722 * red.b() as f32;
        assert!((luma - 120.0).abs() < 1.0);
        assert!(red.r() > red.g() && red.g() == red.b());
    }
}
