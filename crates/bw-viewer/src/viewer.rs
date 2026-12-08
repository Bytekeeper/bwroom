//! Playback, drawing and controls for one replay.
use crate::sound::Sound;
use bw_formats::game_data::{DataFiles, load_game_data};
use bw_render::{Graphics, Overlay, View};
use bw_sim::arena::UnitId;
use bw_sim::state::Sim;
use bw_types::Xy;
use bw_types::ids::UnitTypeId;
use bw_types::map::{CONTROLLER_COMPUTER_GAME, CONTROLLER_OCCUPIED, ReplayFormat};
use eframe::egui;
use web_time::Instant;

/// The game's "fastest" speed: 42 ms per frame.
const FRAME_MS: f64 = 42.0;
/// A copy of the game state is kept every game minute, to seek backwards.
const SNAPSHOT_INTERVAL: i32 = 1440;
/// Copies of the last half minute too, so stepping or jumping back replays only a few frames.
const RECENT_INTERVAL: i32 = 48;
const RECENT_COUNT: usize = 16;
/// Stepping stops after this long within one screen update, so the window stays responsive.
const STEP_BUDGET_MS: u128 = 10;
/// A jump can spend more of each screen update, because nobody needs smooth motion during it.
const SEEK_BUDGET_MS: u128 = 80;
const TEN_SECONDS: i32 = (10_000.0 / FRAME_MS) as i32;
const RACES: [&str; 3] = ["Zerg", "Terran", "Protoss"];
const WORKERS: [UnitTypeId; 3] = [
    UnitTypeId::ZergDrone,
    UnitTypeId::TerranSCV,
    UnitTypeId::ProtossProbe,
];

pub struct Viewer {
    sim: Sim,
    gfx: Graphics,
    snapshots: Vec<Sim>,
    recent: std::collections::VecDeque<Sim>,
    end_frame: i32,
    playing: bool,
    /// The frame a running jump is heading for.
    seeking: Option<i32>,
    speed: f64,
    /// Game frames owed to the clock but not yet played.
    owed: f64,
    last_update: Instant,
    camera: egui::Vec2,
    vision: u8,
    scale: usize,
    /// The size of the map area shown in the last screen update.
    shown: egui::Vec2,
    texture: Option<egui::TextureHandle>,
    minimap_texture: Option<egui::TextureHandle>,
    files: DataFiles,
    /// Shown while the replay plays, for example that a classic replay runs on remastered data.
    note: Option<String>,
    sound: Option<Sound>,
    overlay: Overlay,
    /// Where a left-button drag in the game view started, in map pixels.
    drag_start: Option<egui::Vec2>,
    indexed: Vec<u8>,
    rgba: Vec<u8>,
    /// Why the last dropped replay could not be opened.
    pub error: Option<String>,
    /// Set when the user asks for the file dialog, which the surrounding app opens.
    pub open_clicked: bool,
    pub folder_clicked: bool,
    player_names: Vec<String>,
    /// The game's text table, which holds unit, upgrade and research names.
    stat_txt: Vec<u8>,
    /// Made on the first screen update, as they need the window's graphics context.
    icons: Option<Icons>,
    /// Each player's commands so far, per game frame played, for the APM of any frame.
    command_history: Vec<[u32; 12]>,
}

/// `game/icons.grp` frames: minerals, then gas and supply in the order of `RACES`.
const MINERAL_ICON: usize = 0;
const GAS_ICONS: usize = 1;
const SUPPLY_ICONS: usize = 4;
const ICON_COUNT: usize = 7;

/// Pictures of the game's files. Each can be missing if the files don't have it.
struct Icons {
    /// By the number that unit types, tech and upgrades name.
    commands: Vec<Option<egui::TextureHandle>>,
    resources: Vec<Option<egui::TextureHandle>>,
    /// Per player, in that player's colour and race.
    workers: Vec<Option<egui::TextureHandle>>,
}

pub const NEEDS_REMASTERED: &str =
    "This replay is from the remastered game: choose or drop the remastered install folder.";

#[derive(Clone, Copy, PartialEq)]
enum Icon {
    Back10,
    StepBack,
    Play,
    Pause,
    StepForward,
    Forward10,
}

/// A button with a drawn media icon, as the font's symbols come out too small.
fn icon_button(ui: &mut egui::Ui, icon: Icon) -> egui::Response {
    let response = ui.add(egui::Button::new("").min_size(egui::vec2(34.0, 26.0)));
    let color = ui.style().interact(&response).fg_stroke.color;
    let painter = ui.painter();
    let c = response.rect.center();
    let triangle = |x: f32, right: bool| {
        let (tip, back) = if right {
            (x + 5.0, x - 5.0)
        } else {
            (x - 5.0, x + 5.0)
        };
        let points = vec![
            egui::pos2(back, c.y - 6.0),
            egui::pos2(tip, c.y),
            egui::pos2(back, c.y + 6.0),
        ];
        painter.add(egui::Shape::convex_polygon(
            points,
            color,
            egui::Stroke::NONE,
        ));
    };
    let bar = |x: f32| {
        let rect = egui::Rect::from_center_size(egui::pos2(x, c.y), egui::vec2(3.0, 12.0));
        painter.rect_filled(rect, 0.0, color);
    };
    match icon {
        Icon::Play => triangle(c.x + 1.0, true),
        Icon::Pause => {
            bar(c.x - 3.0);
            bar(c.x + 3.0);
        }
        Icon::StepBack => {
            bar(c.x - 5.0);
            triangle(c.x + 2.0, false);
        }
        Icon::StepForward => {
            triangle(c.x - 2.0, true);
            bar(c.x + 5.0);
        }
        Icon::Back10 => {
            triangle(c.x - 4.0, false);
            triangle(c.x + 5.0, false);
        }
        Icon::Forward10 => {
            triangle(c.x - 5.0, true);
            triangle(c.x + 4.0, true);
        }
    }
    response
}

/// A unit type or research in the players' tree: its icon, with the name on hover.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Tile {
    name: String,
    icon: usize,
    /// A count or upgrade level for the icon's corner.
    number: Option<i32>,
    /// How far along it is, as a bar under the icon.
    percent: Option<i32>,
}

impl Tile {
    fn show(&self, ui: &mut egui::Ui, icons: &Icons) {
        let text = match self.percent {
            Some(percent) => format!("{}  {percent}%", self.name),
            None => self.name.clone(),
        };
        let Some(Some(texture)) = icons.commands.get(self.icon) else {
            ui.label(text);
            return;
        };
        let (rect, response) = ui.allocate_exact_size(texture.size_vec2(), egui::Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, 2.0, egui::Color32::from_gray(25));
        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        painter.image(texture.id(), rect, uv, egui::Color32::WHITE);
        if let Some(number) = self.number {
            let font = egui::FontId::proportional(12.0);
            let corner = rect.right_bottom();
            for (offset, color) in [
                (egui::vec2(0.0, 0.0), egui::Color32::BLACK),
                (egui::vec2(-1.0, -1.0), egui::Color32::WHITE),
            ] {
                painter.text(
                    corner + offset,
                    egui::Align2::RIGHT_BOTTOM,
                    number,
                    font.clone(),
                    color,
                );
            }
        }
        if let Some(percent) = self.percent {
            let mut bar = rect;
            bar.set_top(rect.bottom() - 3.0);
            painter.rect_filled(bar, 0.0, egui::Color32::BLACK);
            bar.set_right(rect.left() + rect.width() * percent as f32 / 100.0);
            painter.rect_filled(bar, 0.0, egui::Color32::GREEN);
        }
        response.on_hover_text(text);
    }
}

/// A drawn eye; open and bright while the view shows this player's vision.
fn eye_button(ui: &mut egui::Ui, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(18.0, 14.0), egui::Sense::click());
    let color = if on {
        egui::Color32::WHITE
    } else if response.hovered() {
        egui::Color32::LIGHT_GRAY
    } else {
        egui::Color32::GRAY
    };
    let c = rect.center();
    let painter = ui.painter();
    painter.add(egui::Shape::ellipse_stroke(
        c,
        egui::vec2(8.0, 5.0),
        egui::Stroke::new(1.5, color),
    ));
    if on {
        painter.circle_filled(c, 3.0, color);
    }
    response
}

/// The game's picture at the height of a line of text, or `fallback` if the files lack it.
fn bar_icon(ui: &mut egui::Ui, texture: &Option<egui::TextureHandle>, fallback: &str) {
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

/// Remastered writes names in UTF-8; classic games wrote them in the system's code page, which
/// for nearly all non-English replays is Korean.
fn decode_name(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::EUC_KR.decode(bytes).0.into_owned(),
    }
}

/// What a replay starts with.
struct Game {
    player_names: Vec<String>,
    note: Option<String>,
    sim: Sim,
    gfx: Graphics,
    end_frame: i32,
    camera: egui::Vec2,
}

impl Game {
    fn load(files: &DataFiles, replay_bytes: &[u8]) -> Result<Game, String> {
        let replay = bw_formats::replay::parse_replay(replay_bytes).map_err(|e| e.to_string())?;
        let remastered = replay.version.format == ReplayFormat::Remastered;
        if remastered && !files.has_remastered() {
            return Err(NEEDS_REMASTERED.into());
        }
        let note = (!remastered && !files.has_classic()).then(|| {
            "A classic replay on the remastered game's data: some tiles differ from 1.16, \
             so it can run differently. The classic archives make it exact."
                .to_string()
        });
        let data = load_game_data(files).map_err(|e| e.to_string())?;
        let melee =
            bw_formats::chk::parse_triggers(&data.melee_triggers).map_err(|e| e.to_string())?;
        let map = bw_formats::chk::parse_map(&replay.map).map_err(|e| e.to_string())?;
        let mut sim = bw_sim::map_load::start_replay(std::rc::Rc::new(data), &replay, &map, &melee)?;
        sim.record_sounds = true;
        let gfx = Graphics::load(files, &sim).map_err(|e| e.to_string())?;
        // Start over the first player's base, as the game's camera does.
        let first = (0..8)
            .find(|&i| sim.players[i].controller != 0)
            .unwrap_or(0);
        let start = sim.start_locations[first];
        Ok(Game {
            player_names: replay.player_names.iter().map(|n| decode_name(n)).collect(),
            note,
            camera: egui::vec2(start.x as f32 - 640.0, start.y as f32 - 400.0),
            end_frame: replay.frame_count,
            sim,
            gfx,
        })
    }
}

impl Viewer {
    /// Starts a replay from the game's archives and the replay file's bytes.
    pub fn new(files: DataFiles, replay_bytes: &[u8], volume: i32) -> Result<Viewer, String> {
        let game = Game::load(&files, replay_bytes)?;
        let mut sound = Sound::new(&files);
        if let Some(s) = &mut sound {
            s.game.volume = volume;
        }
        let stat_txt = files.read("rez/stat_txt.tbl").unwrap_or_default();
        Ok(Viewer {
            player_names: game.player_names,
            stat_txt,
            end_frame: game.end_frame,
            snapshots: vec![game.sim.clone()],
            recent: Default::default(),
            sim: game.sim,
            gfx: game.gfx,
            playing: false,
            seeking: None,
            speed: 1.0,
            owed: 0.0,
            last_update: Instant::now(),
            camera: game.camera,
            vision: 0,
            scale: 1,
            shown: egui::vec2(640.0, 480.0),
            texture: None,
            minimap_texture: None,
            files,
            note: game.note,
            sound,
            overlay: Overlay::default(),
            drag_start: None,
            indexed: Vec::new(),
            rgba: Vec::new(),
            error: None,
            open_clicked: false,
            folder_clicked: false,
            icons: None,
            command_history: vec![[0; 12]],
        })
    }

    /// Switches to another replay, keeping the archives, sound and view settings.
    pub fn open_replay(&mut self, replay_bytes: &[u8]) {
        match Game::load(&self.files, replay_bytes) {
            Ok(game) => {
                self.player_names = game.player_names;
                self.note = game.note;
                self.end_frame = game.end_frame;
                self.snapshots = vec![game.sim.clone()];
                self.recent.clear();
                self.sim = game.sim;
                self.gfx = game.gfx;
                self.icons = None;
                self.command_history = vec![[0; 12]];
                self.camera = game.camera;
                self.playing = false;
                self.seeking = None;
                self.owed = 0.0;
                self.vision = 0;
                self.overlay.selected.clear();
                // The new map can have another size.
                self.minimap_texture = None;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn has_remastered(&self) -> bool {
        self.files.has_remastered()
    }

    pub fn add_remastered(&mut self, files: std::collections::HashMap<String, Vec<u8>>) {
        self.files.add_remastered(files);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        // Browsers allow sound only after the user did something, so start it on a click.
        if ui.input(|i| i.pointer.any_pressed() || i.key_pressed(egui::Key::Space))
            && let Some(sound) = &mut self.sound
        {
            sound.start_output();
        }
        self.play();
        // Read here, not later: dragging the slider starts a jump on every update, and a jump that
        // the update above already finished must still show its picture.
        let jumping = self.seeking.is_some();
        if self.icons.is_none() {
            self.icons = Some(self.make_icons(ui.ctx()));
        }
        egui::Panel::top("controls").show(ui, |ui| self.controls(ui));
        egui::Panel::left("players")
            .resizable(true)
            .show(ui, |ui| self.players(ui));
        egui::Panel::right("minimap")
            .resizable(false)
            .show(ui, |ui| {
                self.minimap(ui);
                ui.separator();
                self.selection(ui);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                self.game_view(ui, jumping);
                self.player_bar(ui.ctx(), rect);
            });
        ui.ctx().request_repaint();
    }

    fn step(&mut self) {
        let frame = self.sim.current_frame;
        if frame % SNAPSHOT_INTERVAL == 0
            && self.snapshots.len() as i32 == frame / SNAPSHOT_INTERVAL
        {
            self.snapshots.push(self.sim.clone());
        }
        // Copies far from a jump's target would be pushed out of the queue before it arrives.
        let keep_recent = self
            .seeking
            .is_none_or(|target| target - frame <= RECENT_COUNT as i32 * RECENT_INTERVAL);
        if keep_recent
            && frame % RECENT_INTERVAL == 0
            && self.recent.back().is_none_or(|r| r.current_frame < frame)
        {
            if self.recent.len() == RECENT_COUNT {
                self.recent.pop_front();
            }
            self.recent.push_back(self.sim.clone());
        }
        self.sim.replay_next_frame();
        if self.sim.current_frame as usize == self.command_history.len() {
            self.command_history.push(self.sim.action_st.command_counts);
        }
    }

    #[cfg(test)]
    pub fn play_frames_for_test(&mut self, frames: i32) -> Vec<bw_sim::state::SoundEvent> {
        let mut events = Vec::new();
        for _ in 0..frames {
            self.step();
            events.append(&mut self.sim.sounds);
        }
        events
    }

    /// The frame shown once any running jump is done, so jumps during a jump add up.
    fn goal_frame(&self) -> i32 {
        self.seeking.unwrap_or(self.sim.current_frame)
    }

    fn step_forward(&mut self) {
        self.playing = false;
        self.seek(self.goal_frame() + 1);
    }

    fn step_back(&mut self) {
        self.playing = false;
        self.seek(self.goal_frame() - 1);
    }

    /// Starts a jump. The screen updates simulate the frames up to the target.
    pub fn seek(&mut self, target: i32) {
        let target = target.clamp(0, self.end_frame);
        let minute = ((target / SNAPSHOT_INTERVAL) as usize).min(self.snapshots.len() - 1);
        let mut best = &self.snapshots[minute];
        for r in &self.recent {
            if r.current_frame <= target && r.current_frame > best.current_frame {
                best = r;
            }
        }
        if target < self.sim.current_frame || best.current_frame > self.sim.current_frame {
            self.sim = best.clone();
            // This screen update still draws the selection, on the older state.
            self.overlay.selected.retain(|&u| !self.sim.unit_dead(u));
        }
        self.seeking = Some(target);
    }

    fn advance_seek(&mut self, target: i32) {
        let started = Instant::now();
        while self.sim.current_frame < target
            && !self.sim.replay_is_done()
            && started.elapsed().as_millis() < SEEK_BUDGET_MS
        {
            self.step();
            self.sim.sounds.clear();
        }
        if self.sim.current_frame >= target || self.sim.replay_is_done() {
            self.seeking = None;
        }
        self.overlay.selected.retain(|&u| !self.sim.unit_dead(u));
    }

    fn play(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_update).as_secs_f64() * 1000.0;
        self.last_update = now;
        if let Some(target) = self.seeking {
            self.advance_seek(target);
            return;
        }
        if !self.playing {
            return;
        }
        self.owed += elapsed * self.speed / FRAME_MS;
        let started = Instant::now();
        while self.owed >= 1.0 && !self.sim.replay_is_done() {
            self.step();
            self.owed -= 1.0;
            if started.elapsed().as_millis() > STEP_BUDGET_MS {
                // Too slow to keep up: play on from here instead of falling ever further behind.
                self.owed = 0.0;
            }
        }
        if self.sim.replay_is_done() {
            self.playing = false;
        }
        let sounds = std::mem::take(&mut self.sim.sounds);
        if let Some(sound) = &mut self.sound {
            let screen = (
                self.camera.x as i32,
                self.camera.y as i32,
                self.shown.x as i32,
                self.shown.y as i32,
            );
            for event in sounds {
                sound.play(&self.files, event, screen);
            }
        }
        self.overlay.selected.retain(|&u| !self.sim.unit_dead(u));
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Open…").on_hover_text("another replay").clicked() {
                self.open_clicked = true;
            }
            if !self.files.has_remastered()
                && ui
                    .button("Remastered…")
                    .on_hover_text("the remastered install folder, for remastered replays")
                    .clicked()
            {
                self.folder_clicked = true;
            }
            if icon_button(ui, Icon::Back10)
                .on_hover_text("back 10 seconds (J)")
                .clicked()
            {
                self.seek(self.goal_frame() - TEN_SECONDS);
            }
            if icon_button(ui, Icon::StepBack)
                .on_hover_text("back one frame (,)")
                .clicked()
            {
                self.step_back();
            }
            let play = if self.playing {
                Icon::Pause
            } else {
                Icon::Play
            };
            if icon_button(ui, play)
                .on_hover_text("play or pause (Space)")
                .clicked()
            {
                self.playing = !self.playing;
            }
            if icon_button(ui, Icon::StepForward)
                .on_hover_text("forward one frame (.)")
                .clicked()
            {
                self.step_forward();
            }
            if icon_button(ui, Icon::Forward10)
                .on_hover_text("forward 10 seconds (L)")
                .clicked()
            {
                self.seek(self.goal_frame() + TEN_SECONDS);
            }
            egui::ComboBox::from_id_salt("speed")
                .selected_text(format!("{}x", self.speed))
                .show_ui(ui, |ui| {
                    for s in [0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0] {
                        ui.selectable_value(&mut self.speed, s, format!("{s}x"));
                    }
                });
            egui::ComboBox::from_id_salt("scale")
                .selected_text(format!("zoom {}x", self.scale))
                .show_ui(ui, |ui| {
                    for s in [1, 2] {
                        ui.selectable_value(&mut self.scale, s, format!("zoom {s}x"));
                    }
                });
            let mut frame = self.goal_frame();
            let slider_width = (ui.available_width() - 160.0).max(100.0);
            ui.spacing_mut().slider_width = slider_width;
            let slider = egui::Slider::new(&mut frame, 0..=self.end_frame).text("frame");
            let response = ui.add(slider);
            if response.changed() {
                self.seek(frame);
            }
            if self.seeking.is_some() {
                // egui keeps its default handle inside the slider by this much; the mark must match.
                let inset = response.rect.height() / 2.5 * 0.75;
                let done = self.sim.current_frame as f32 / self.end_frame.max(1) as f32;
                let x = response.rect.left() + inset + (slider_width - 2.0 * inset) * done;
                ui.painter()
                    .vline(x, response.rect.y_range(), (2.0, egui::Color32::GREEN));
            }
            let seconds = self.sim.current_frame as f64 * FRAME_MS / 1000.0;
            ui.label(format!(
                "{}:{:02}",
                seconds as i32 / 60,
                seconds as i32 % 60
            ));
        });
        if let Some(e) = &self.error {
            ui.colored_label(egui::Color32::RED, format!("cannot open the replay: {e}"));
        }
        if let Some(note) = &self.note {
            ui.colored_label(egui::Color32::from_rgb(200, 140, 0), note);
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.overlay.all_health_bars, "all health bars");
            if let Some(sound) = &mut self.sound {
                ui.add(egui::Slider::new(&mut sound.game.volume, 0..=100).text("volume"));
            }
            ui.separator();
            ui.label("Vision:");
            ui.selectable_value(&mut self.vision, 0, "all");
        });
    }

    /// During a long jump the picture stays frozen, because drawing it would cost most of the
    /// time of each update, and nothing on it can be selected.
    fn game_view(&mut self, ui: &mut egui::Ui, jumping: bool) {
        let size = ui.available_size();
        let (width, height) = (
            (size.x as usize / self.scale).max(1),
            (size.y as usize / self.scale).max(1),
        );
        let map = egui::vec2(
            self.sim.map_tile_width as f32 * 32.0,
            self.sim.map_tile_height as f32 * 32.0,
        );
        let shown = egui::vec2(width as f32, height as f32);
        self.shown = shown;
        self.camera = self.camera.min(map - shown).max(egui::Vec2::ZERO);
        let view = View {
            x: self.camera.x as i32,
            y: self.camera.y as i32,
            width,
            height,
            vision: self.vision,
        };
        if !jumping || self.texture.is_none() {
            self.indexed.resize(width * height, 0);
            self.rgba.resize(width * height * 4, 0);
            bw_render::draw(
                &self.sim,
                &self.gfx,
                &view,
                &self.overlay,
                &mut self.indexed,
            );
            bw_render::to_rgba(&self.gfx, &self.indexed, &mut self.rgba);
            let image = egui::ColorImage::from_rgba_unmultiplied([width, height], &self.rgba);
            let texture = self.texture.get_or_insert_with(|| {
                ui.ctx()
                    .load_texture("game", image.clone(), egui::TextureOptions::NEAREST)
            });
            texture.set(image, egui::TextureOptions::NEAREST);
        }
        let texture = self.texture.as_ref().expect("drawn above");
        let shown_size = shown * self.scale as f32;
        let response = ui
            .add(egui::Image::new((texture.id(), shown_size)).sense(egui::Sense::click_and_drag()));
        let scale = self.scale as f32;
        let camera = self.camera;
        let to_map = |p: egui::Pos2| camera + (p - response.rect.min) / scale;
        // Right drag scrolls; a left click selects a unit, a left drag the units in a box.
        if response.dragged_by(egui::PointerButton::Secondary) {
            self.camera -= response.drag_delta() / scale;
        }
        let pointer = response.interact_pointer_pos();
        if response.drag_started_by(egui::PointerButton::Primary) {
            self.drag_start = pointer.map(to_map);
        }
        let map_xy = |v: egui::Vec2| bw_types::Xy::new(v.x as i32, v.y as i32);
        if let (Some(start), Some(p)) = (self.drag_start, pointer) {
            let end = to_map(p);
            let rect = egui::Rect::from_two_pos(
                response.rect.min + (start - self.camera) * scale,
                response.rect.min + (end - self.camera) * scale,
            );
            ui.painter().rect_stroke(
                rect,
                0.0,
                (1.0, egui::Color32::GREEN),
                egui::StrokeKind::Inside,
            );
            if response.drag_stopped() {
                if !jumping {
                    self.overlay.selected =
                        bw_render::units_in(&self.sim, map_xy(start), map_xy(end), self.vision);
                }
                self.drag_start = None;
            }
        }
        if response.clicked()
            && !jumping
            && let Some(p) = pointer
        {
            let at = map_xy(to_map(p));
            self.overlay.selected = bw_render::unit_at(&self.sim, &self.gfx, at, self.vision)
                .into_iter()
                .collect();
        }
        if !jumping {
            self.draw_targets(ui, response.rect.min);
        }
        let keys = ui.input(|i| {
            let mut v = egui::Vec2::ZERO;
            if i.key_down(egui::Key::ArrowLeft) {
                v.x -= 1.0;
            }
            if i.key_down(egui::Key::ArrowRight) {
                v.x += 1.0;
            }
            if i.key_down(egui::Key::ArrowUp) {
                v.y -= 1.0;
            }
            if i.key_down(egui::Key::ArrowDown) {
                v.y += 1.0;
            }
            v
        });
        self.camera += keys * 24.0;
        let key = |k| ui.input(|i| i.key_pressed(k));
        if key(egui::Key::Space) {
            self.playing = !self.playing;
        }
        if key(egui::Key::J) {
            self.seek(self.goal_frame() - TEN_SECONDS);
        }
        if key(egui::Key::L) {
            self.seek(self.goal_frame() + TEN_SECONDS);
        }
        if key(egui::Key::Comma) {
            self.step_back();
        }
        if key(egui::Key::Period) {
            self.step_forward();
        }
    }

    /// Where a unit's order points: the target unit's position if it has one, else the place.
    fn target_position(&self, unit: UnitId, pos: Xy) -> Option<Xy> {
        if unit.is_some() && !self.sim.unit_dead(unit) {
            let sprite = self.sim.units[unit].sprite;
            return sprite.is_some().then(|| self.sim.sprites[sprite].position);
        }
        (pos != Xy::default()).then_some(pos)
    }

    /// Lines from each selected unit to its order's target, then on through its queued orders.
    fn draw_targets(&self, ui: &egui::Ui, origin: egui::Pos2) {
        let scale = self.scale as f32;
        let camera = self.camera;
        let to_screen = |p: Xy| origin + (egui::vec2(p.x as f32, p.y as f32) - camera) * scale;
        let painter = ui.painter();
        for &u in &self.overlay.selected {
            let unit = &self.sim.units[u];
            let mut from = self.sim.sprites[unit.sprite].position;
            let target = unit.order_target;
            let enemy = target.unit.is_some() && self.sim.units[target.unit].owner != unit.owner;
            let color = if enemy {
                egui::Color32::RED
            } else {
                egui::Color32::GREEN
            };
            if let Some(to) = self.target_position(target.unit, target.pos) {
                painter.line_segment([to_screen(from), to_screen(to)], (1.0, color));
                painter.circle_stroke(to_screen(to), 3.0, (1.0, color));
                from = to;
            }
            for node in self.sim.unit_order_queue[u.idx()].to_vec(&self.sim.order_links) {
                let t = self.sim.orders[node].target;
                if let Some(to) = self.target_position(t.unit, t.position) {
                    let color = egui::Color32::YELLOW;
                    painter.line_segment([to_screen(from), to_screen(to)], (1.0, color));
                    painter.circle_stroke(to_screen(to), 2.0, (1.0, color));
                    from = to;
                }
            }
        }
    }

    /// A string of the game's text table, without its colour and hotkey codes; `index` counts from 1.
    fn text(&self, index: i32, fallback: impl FnOnce() -> String) -> String {
        let s = bw_formats::game_data::tbl_string(&self.stat_txt, index.max(1) as usize)
            .unwrap_or_default();
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        if s.is_empty() { fallback() } else { s }
    }

    fn unit_name(&self, ut: UnitTypeId) -> String {
        self.text(ut as i32 + 1, || format!("{ut:?}"))
    }

    /// Leaves out observers and empty slots, but keeps a player who lost all units.
    fn is_playing(&self, p: usize) -> bool {
        let start = &self.snapshots[0];
        let controller = self.sim.players[p].controller;
        (controller == CONTROLLER_OCCUPIED || controller == CONTROLLER_COMPUTER_GAME)
            && (!start.player_units[p]
                .to_vec(&start.player_unit_links)
                .is_empty()
                || !self.sim.player_units[p]
                    .to_vec(&self.sim.player_unit_links)
                    .is_empty())
    }

    /// The player's upgrades and the tech gained since the start, sorted by name.
    fn researched(&self, p: usize) -> Vec<Tile> {
        let sim = &self.sim;
        // All players start with some tech of every race, which they did not research.
        let start = &self.snapshots[0].tech_researched[p];
        let mut tiles: Vec<Tile> = (0..start.len())
            .filter(|&t| sim.tech_researched[p][t] && !start[t])
            .map(|t| Tile {
                name: self.text(sim.tech_types[t].label, || format!("tech {t}")),
                icon: sim.tech_types[t].icon as usize,
                number: None,
                percent: None,
            })
            .collect();
        for (i, &level) in sim.upgrade_levels[p].iter().enumerate() {
            let label = sim.upgrade_types[i].label;
            // Unused upgrades have no name, but a map can still set their level.
            if level == 0 || label == 0 {
                continue;
            }
            let name = self.text(label, || format!("upgrade {i}"));
            let levels = sim.upgrade_types[i].max_level > 1;
            tiles.push(Tile {
                name: if levels {
                    format!("{name} {level}")
                } else {
                    name
                },
                icon: sim.upgrade_types[i].icon as usize,
                number: levels.then_some(level),
                percent: None,
            });
        }
        tiles.sort();
        tiles
    }

    /// Each player's units, and what they are building or researching.
    fn players(&mut self, ui: &mut egui::Ui) {
        let sim = &self.sim;
        let icons = self.icons.as_ref().unwrap();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for p in 0..8 {
                if !self.is_playing(p) {
                    continue;
                }
                let player = &sim.players[p];
                let palette_index = self.gfx.player_colors[player.color as usize % 16][0] as usize;
                let rgb = &self.gfx.palette[4 * palette_index..4 * palette_index + 3];
                let color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                let name = self.player_names.get(p).map_or("", |n| n.as_str());
                let race = RACES.get(player.race as usize).copied().unwrap_or("");
                ui.horizontal(|ui| {
                    ui.colored_label(color, "■");
                    ui.strong(format!("{name}  ({race})"));
                });
                // By name, as siege tanks in either mode are two unit types of one name.
                let mut done: Vec<(UnitTypeId, String, i32)> = Vec::new();
                let mut building: Vec<Tile> = Vec::new();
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
                    match made {
                        Some(made) => {
                            let total = sim.unit_types[made as usize].build_time.max(1);
                            let percent = 100 - unit.remaining_build_time * 100 / total;
                            building.push(Tile {
                                name: self.unit_name(made),
                                icon: made as usize,
                                number: None,
                                percent: Some(percent.clamp(0, 100)),
                            });
                        }
                        None => {
                            let name = self.unit_name(ut);
                            match done.iter_mut().find(|d| d.1 == name) {
                                Some(d) => d.2 += 1,
                                None => done.push((ut, name, 1)),
                            }
                        }
                    }
                    if let Some(tech) = unit.building_researching_type {
                        let total = sim.tech_types[tech as usize].research_time.max(1);
                        let left = unit.building_upgrade_research_time;
                        let name =
                            self.text(sim.tech_types[tech as usize].label, || format!("{tech:?}"));
                        building.push(Tile {
                            name,
                            icon: sim.tech_types[tech as usize].icon as usize,
                            number: None,
                            percent: Some(100 - left * 100 / total),
                        });
                    }
                    if let Some(upgrade) = unit.building_upgrading_type {
                        let t = &sim.upgrade_types[upgrade as usize];
                        let level = unit.building_upgrading_level;
                        let total = (t.time_cost_base + t.time_cost_factor * (level - 1)).max(1);
                        let left = unit.building_upgrade_research_time;
                        let name = self.text(t.label, || format!("{upgrade:?}"));
                        let multiple = t.max_level > 1;
                        building.push(Tile {
                            name: if multiple {
                                format!("{name} {level}")
                            } else {
                                name
                            },
                            icon: t.icon as usize,
                            number: multiple.then_some(level),
                            percent: Some(100 - left * 100 / total),
                        });
                    }
                }
                done.sort();
                let count: i32 = done.iter().map(|d| d.2).sum();
                egui::CollapsingHeader::new(format!("units ({count})"))
                    .id_salt(("units", p))
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (ut, name, n) in &done {
                                let tile = Tile {
                                    name: format!("{n}× {name}"),
                                    icon: *ut as usize,
                                    number: (*n > 1).then_some(*n),
                                    percent: None,
                                };
                                tile.show(ui, icons);
                            }
                        });
                    });
                building.sort();
                egui::CollapsingHeader::new(format!("in production ({})", building.len()))
                    .id_salt(("building", p))
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for tile in &building {
                                tile.show(ui, icons);
                            }
                        });
                    });
                let researched = self.researched(p);
                egui::CollapsingHeader::new(format!("researched ({})", researched.len()))
                    .id_salt(("researched", p))
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for tile in &researched {
                                tile.show(ui, icons);
                            }
                        });
                    });
                ui.separator();
            }
        });
    }

    fn make_icons(&self, ctx: &egui::Context) -> Icons {
        let texture = |name: String, width: usize, height: usize, rgba: &[u8]| {
            let image = egui::ColorImage::from_rgba_unmultiplied([width, height], rgba);
            ctx.load_texture(name, image, egui::TextureOptions::NEAREST)
        };
        let resources = (0..ICON_COUNT)
            .map(|i| {
                let rgba = self.gfx.icon_rgba(i)?;
                let size = bw_render::ICON_SIZE;
                Some(texture(format!("icon {i}"), size, size, &rgba))
            })
            .collect();
        let workers = (0..8)
            .map(|p| {
                let player = &self.sim.players[p];
                let worker = WORKERS[(player.race as usize).min(2)];
                let (w, h, rgba) = self
                    .gfx
                    .unit_rgba(&self.sim, worker, player.color as usize)?;
                Some(texture(format!("worker {p}"), w, h, &rgba))
            })
            .collect();
        let [width, height] = bw_render::COMMAND_ICON_SIZE;
        let commands = (0..self.gfx.command_icons.frames.len())
            .map(|i| {
                let rgba = self.gfx.command_icon_rgba(i)?;
                Some(texture(format!("command {i}"), width, height, &rgba))
            })
            .collect();
        Icons {
            commands,
            resources,
            workers,
        }
    }

    /// One row per player over the game view: vision button, name, resources, workers, supply, APM.
    fn player_bar(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let mut toggled = None;
        egui::Area::new(egui::Id::unique("player bar"))
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(rect.right_top() + egui::vec2(-8.0, 8.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_black_alpha(215))
                    .corner_radius(6.0)
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        egui::Grid::new("player bar grid")
                            .spacing([10.0, 2.0])
                            .show(ui, |ui| {
                                for p in (0..8).filter(|&p| self.is_playing(p)) {
                                    if self.player_bar_row(ui, p) {
                                        toggled = Some(p);
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            });
        if let Some(p) = toggled {
            self.vision ^= 1 << p;
        }
    }

    /// The rate of commands over the last 10 seconds, or since the start, as the openbw viewer does.
    fn apm(&self, p: usize) -> u32 {
        let frame = self.sim.current_frame;
        let window = frame.min(TEN_SECONDS);
        if window == 0 {
            return 0;
        }
        let now = self.command_history[frame as usize][p];
        let before = self.command_history[(frame - window) as usize][p];
        ((now - before) as f64 * 60_000.0 / FRAME_MS / window as f64) as u32
    }

    /// Returns whether the player's vision button was clicked.
    fn player_bar_row(&self, ui: &mut egui::Ui, p: usize) -> bool {
        let sim = &self.sim;
        let player = &sim.players[p];
        let icons = self.icons.as_ref().unwrap();
        let race = (player.race as usize).min(2);
        let number = |ui: &mut egui::Ui, text: String| {
            ui.label(egui::RichText::new(text).monospace());
        };
        let clicked = eye_button(ui, self.vision & (1 << p) != 0)
            .on_hover_text("show what this player sees")
            .clicked();
        let palette_index = self.gfx.player_colors[player.color as usize % 16][0] as usize;
        let rgb = &self.gfx.palette[4 * palette_index..4 * palette_index + 3];
        let name = self.player_names.get(p).map_or("", |n| n.as_str());
        ui.label(
            egui::RichText::new(name)
                .strong()
                .color(egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2])),
        );
        ui.horizontal(|ui| {
            bar_icon(ui, &icons.resources[MINERAL_ICON], "minerals");
            number(ui, sim.current_minerals[p].to_string());
        });
        ui.horizontal(|ui| {
            bar_icon(ui, &icons.resources[GAS_ICONS + race], "gas");
            number(ui, sim.current_gas[p].to_string());
        });
        let workers = sim.player_units[p]
            .to_vec(&sim.player_unit_links)
            .into_iter()
            .filter(|&u| sim.u_completed(u) && sim.ut_worker(sim.units[u].unit_type))
            .count();
        ui.horizontal(|ui| {
            bar_icon(ui, &icons.workers[p], "workers");
            number(ui, workers.to_string());
        });
        ui.horizontal(|ui| {
            // A player can hold supply of other races, for example after mind control.
            for r in 0..3 {
                if r == race || sim.supply_used[p][r].0 > 0 || sim.supply_available[p][r].0 > 0 {
                    bar_icon(ui, &icons.resources[SUPPLY_ICONS + r], "supply");
                    // Supply is counted in halves, as zerglings take half a unit.
                    let used = sim.supply_used[p][r].0 / 2;
                    let available = (sim.supply_available[p][r].0 / 2).min(200);
                    number(ui, format!("{used} / {available}"));
                }
            }
        });
        ui.horizontal(|ui| {
            ui.small("APM");
            number(ui, self.apm(p).to_string());
        })
        .response
        .on_hover_text("commands per minute over the last 10 seconds");
        clicked
    }

    fn describe_target(&self, unit: UnitId, pos: Xy) -> String {
        if unit.is_some() {
            let t = &self.sim.units[unit];
            format!(
                "#{} {} (player {})",
                unit.idx(),
                self.unit_name(t.unit_type),
                t.owner + 1
            )
        } else if pos != Xy::default() {
            format!("({}, {})", pos.x, pos.y)
        } else {
            "none".into()
        }
    }

    /// The selected units with their current order, target and queued orders.
    fn selection(&mut self, ui: &mut egui::Ui) {
        let mut select = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for &u in &self.overlay.selected {
                let unit = &self.sim.units[u];
                ui.strong(format!(
                    "#{} {} (player {})",
                    u.idx(),
                    self.unit_name(unit.unit_type),
                    unit.owner + 1
                ));
                ui.label(format!(
                    "hp {}  shields {}  energy {}",
                    unit.hp.integer_part(),
                    unit.shield_points.integer_part(),
                    unit.energy.integer_part()
                ));
                let pos = self.sim.sprites[unit.sprite].position;
                ui.label(format!(
                    "position {}, {}  tile {}, {}",
                    pos.x,
                    pos.y,
                    pos.x / 32,
                    pos.y / 32
                ));
                ui.label(format!(
                    "order {:?}, state {}",
                    unit.order_type, unit.order_state
                ));
                let target = unit.order_target;
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "target {}",
                        self.describe_target(target.unit, target.pos)
                    ));
                    if target.unit.is_some() && ui.small_button("select").clicked() {
                        select = Some(target.unit);
                    }
                });
                for node in self.sim.unit_order_queue[u.idx()].to_vec(&self.sim.order_links) {
                    let o = self.sim.orders[node];
                    let t = self.describe_target(o.target.unit, o.target.position);
                    ui.label(format!("  then {:?} → {t}", o.order_type));
                }
                ui.add_space(4.0);
            }
        });
        if let Some(u) = select
            && !self.sim.unit_dead(u)
        {
            self.overlay.selected = vec![u];
        }
    }

    /// The whole map at one pixel per tile, scaled up; click or drag on it to move the camera.
    fn minimap(&mut self, ui: &mut egui::Ui) {
        let (w, h) = (self.sim.map_tile_width, self.sim.map_tile_height);
        let mut indexed = vec![0; w * h];
        bw_render::draw_minimap(&self.sim, &self.gfx, self.vision, &mut indexed);
        let mut rgba = vec![0; w * h * 4];
        bw_render::to_rgba(&self.gfx, &indexed, &mut rgba);
        let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
        let texture = self.minimap_texture.get_or_insert_with(|| {
            ui.ctx()
                .load_texture("minimap", image.clone(), egui::TextureOptions::NEAREST)
        });
        texture.set(image, egui::TextureOptions::NEAREST);
        let scale = 256.0 / w.max(h) as f32;
        let size = egui::vec2(w as f32, h as f32) * scale;
        let response =
            ui.add(egui::Image::new((texture.id(), size)).sense(egui::Sense::click_and_drag()));
        // One minimap pixel is one tile, 32 map pixels.
        let to_screen = |map: egui::Vec2| response.rect.min + map / 32.0 * scale;
        let view =
            egui::Rect::from_min_max(to_screen(self.camera), to_screen(self.camera + self.shown));
        ui.painter().rect_stroke(
            view,
            0.0,
            (1.0, egui::Color32::WHITE),
            egui::StrokeKind::Inside,
        );
        if let Some(pos) = response.interact_pointer_pos() {
            let map = (pos - response.rect.min) / scale * 32.0;
            self.camera = map - self.shown / 2.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The remastered install alone plays remastered and classic replays, and its tile pictures
    /// cover every tile a remastered map uses. Needs the install and replays; skipped without.
    #[test]
    fn a_remastered_install_alone_plays_replays() {
        let home = std::env::var("HOME").unwrap();
        let install = format!("{home}/Games/battlenet/drive_c/Program Files (x86)/StarCraft");
        let downloads = format!("{home}/Downloads");
        let source = bw_formats::casc::DirSource(install.clone().into());
        let Ok(remastered) = bw_formats::casc::block_on(bw_formats::game_data::extract_remastered(
            &source,
            |_, _| {},
        )) else {
            eprintln!("skipped: no remastered install in {install}");
            return;
        };
        let (Ok(rm_replay), Ok(classic_replay)) = (
            std::fs::read(format!("{downloads}/1932192Jane-Doe-1.2.rep")),
            std::fs::read(format!("{downloads}/Styx_vs_Bana.rep")),
        ) else {
            eprintln!("skipped: replays missing");
            return;
        };
        let files = || {
            let mut files = DataFiles::default();
            files.add_remastered(remastered.clone());
            files
        };

        let mut viewer = Viewer::new(files(), &rm_replay, 0).unwrap();
        assert!(viewer.note.is_none());
        let gfx = &viewer.gfx;
        for &tile in &viewer.sim.tiles_mega_tile_index {
            let megatile = gfx
                .megatiles
                .get(tile as usize)
                .expect("tile has no picture");
            assert!(
                megatile
                    .iter()
                    .all(|&m| (m as usize / 2) < gfx.minitiles.len())
            );
        }
        assert!(!viewer.play_frames_for_test(3000).is_empty());

        let viewer = Viewer::new(files(), &classic_replay, 0).unwrap();
        assert!(viewer.note.is_some());
    }

    /// A jump back must not keep units selected that the earlier frame does not have yet: the
    /// same screen update draws their order lines. Needs the install and a replay; skipped without.
    #[test]
    fn a_jump_back_drops_units_not_yet_made() {
        let home = std::env::var("HOME").unwrap();
        let install = format!("{home}/Games/battlenet/drive_c/Program Files (x86)/StarCraft");
        let source = bw_formats::casc::DirSource(install.clone().into());
        let Ok(remastered) = bw_formats::casc::block_on(bw_formats::game_data::extract_remastered(
            &source,
            |_, _| {},
        )) else {
            eprintln!("skipped: no remastered install in {install}");
            return;
        };
        let Ok(replay) = std::fs::read(format!("{home}/Downloads/1932192Jane-Doe-1.2.rep")) else {
            eprintln!("skipped: replay missing");
            return;
        };
        let mut files = DataFiles::default();
        files.add_remastered(remastered);
        let mut viewer = Viewer::new(files, &replay, 0).unwrap();
        viewer.play_frames_for_test(3000);
        let born_later = (0..viewer.sim.units.len())
            .map(|i| UnitId(i as u32))
            .find(|&u| !viewer.sim.unit_dead(u) && viewer.snapshots[0].unit_dead(u))
            .expect("a unit made after frame 0");
        viewer.overlay.selected = vec![born_later];
        viewer.seek(0);
        for &u in &viewer.overlay.selected {
            assert!(viewer.sim.units[u].sprite.is_some());
        }
    }
}
