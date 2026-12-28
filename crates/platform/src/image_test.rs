use onbit_core::{Action, Application, Ui, media::Raster};
use std::{cell::Cell, rc::Rc};

pub(crate) struct Picture(pub Rc<Cell<i32>>, pub Raster);

impl Application for Picture {
    fn title(&self) -> &str {
        "Picture"
    }
    fn size(&self) -> (i32, i32) {
        (400, 300)
    }
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
    fn render(&self) -> Ui {
        let n = self.0.get();
        let mut ui = Ui::default();
        ui.raster_image([n, n, n, n], &self.1);
        ui
    }
}
