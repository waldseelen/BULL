use super::*;
use native::*;
use state::App;

impl App {
    pub fn toggle(&mut self) {
        if self.visible {
            self.hide(true);
        } else {
            self.show();
        }
    }
    pub fn menu(&mut self) {
        let items = [
            "Show BULL",
            "Settings…",
            "Reindex",
            "Open config",
            "Launch at startup",
            "Quit",
        ];
        let checked = if self.c.launch_at_startup {
            4
        } else {
            usize::MAX
        };
        let command = pop(self.w, &items.map(String::from), checked);
        match command {
            1 => self.show(),
            2 => self.open_settings(),
            3 => self.reindex(),
            4 => self.config_file(),
            5 => {
                let mut c = (*self.c).clone();
                c.launch_at_startup = !c.launch_at_startup;
                if let Err(e) = self.apply(c, true) {
                    error(self.w, &e);
                }
            }
            6 => unsafe { PostQuitMessage(0) },
            _ => (),
        }
    }
}
