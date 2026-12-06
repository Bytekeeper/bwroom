use crate::state::*;

impl Sim {
    pub(crate) fn process_frame(&mut self) {
        self.recede_creep();

        if self.update_tiles_countdown == 0 {
            self.update_tiles_countdown = 100;
        }
        self.update_tiles_countdown -= 1;
        self.update_tiles = self.update_tiles_countdown == 0;

        if self.update_tiles {
            for v in self.tiles.iter_mut() {
                v.visible = 0xff;
            }
        }

        self.update_units();
        self.update_bullets();
        self.update_thingies();
    }

    pub fn next_frame(&mut self) {
        self.current_frame += 1;
        self.process_frame();
        self.process_triggers();
    }
}
