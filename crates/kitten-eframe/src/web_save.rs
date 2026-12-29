use super::{App, Cell, Game, Id, Instant, ScrollArea, egui, io};
use kitten_core::{
    interop::{self, WebExport, WebImport},
    statistics::Statistic,
};

pub(super) struct Preview {
    pub source: String,
    pub import: WebImport,
}
pub(super) enum Transfer {
    Import(String),
    Preview(Box<Preview>),
    Export(WebExport),
}
fn preview(import: &WebImport) -> String {
    let mut text = format!(
        "Year {} · {} kittens\n\n",
        import.game.calendar.year,
        import.game.village.kittens.len()
    );
    for notice in &import.notices {
        text.push_str(&format!("• {notice}\n"));
    }
    text
}
impl App {
    pub(super) fn preview_web_import(&mut self, text: &str) {
        match self.clock.map(|clock| clock()).transpose().and_then(|now| {
            interop::import_web_save(text, now.unwrap_or(0)).map_err(io::Error::other)
        }) {
            Ok(import) => {
                self.error = None;
                self.web_transfer = Some(Transfer::Preview(Box::new(Preview {
                    source: text.to_owned(),
                    import,
                })));
            }
            Err(error) => {
                self.error = Some(format!(
                    "Import preview failed: {error}. Current run remains open."
                ))
            }
        }
    }
    pub(super) fn commit_web_import(&mut self) {
        let Some(Transfer::Preview(import)) = &self.web_transfer else {
            return;
        };
        match self.clock.map(|clock| clock()).transpose().and_then(|now| {
            let replacement = interop::import_web_save(&import.source, now.unwrap_or(0))
                .map_err(io::Error::other)?
                .game;
            match now {
                Some(now) => self
                    .store
                    .save_replacement_at(&self.game, &replacement, now)?,
                None => self.store.save_replacement(&self.game, &replacement)?,
            }
            Ok(replacement)
        }) {
            Ok(replacement) => {
                self.web_transfer = None;
                self.replace_game(
                    replacement,
                    "Imported web save. Previous run saved in the backup.",
                );
            }
            Err(error) => {
                self.error = Some(format!(
                    "Import failed: {error}. Current run remains open; retry or cancel."
                ))
            }
        }
    }
    pub(super) fn replace_game(&mut self, replacement: Game, message: &str) {
        self.error = None;
        self.log.clear();
        self.batch = 1;
        self.game = replacement;
        self.resource_history.clear();
        self.action_feedback = crate::feedback::ActionFeedback::default();
        self.unlock_notices = crate::feedback::UnlockNotices::new(&self.game);
        self.preferences.normalize(&self.game);
        self.next_tick = Instant::now() + Self::step();
        self.last_save = Instant::now();
        self.census_pages = [0; 4];
        self.known_statistics = [
            Cell::new(Statistic::LIFETIME[..4].iter().copied().collect()),
            Cell::default(),
        ];
        self.message(message);
    }
    pub(super) fn web_dialog(&mut self, ctx: &egui::Context) {
        let Some(transfer) = self.web_transfer.as_mut() else {
            return;
        };
        let mut parse = false;
        let mut accept = false;
        let mut cancel = false;
        let modal=egui::Modal::new(Id::new("web-save-transfer")).show(ctx,|ui|{
            ui.set_width(600.0);
            match transfer {
                Transfer::Import(text)=>{
                    ui.heading("Import web save");
                    ui.label("Paste a web export or web JSON. Preview and confirmation precede replacement.");
                    ScrollArea::vertical().max_height(300.0).show(ui,|ui|{
                        ui.add(egui::TextEdit::multiline(text).desired_rows(10).desired_width(f32::INFINITY).char_limit(16*1024*1024));
                    });
                    parse=ui.add_enabled(!text.trim().is_empty(),egui::Button::new("Preview import")).clicked();
                }
                Transfer::Preview(import)=>{
                    ui.heading("Replace current run");
                    ScrollArea::vertical().max_height(360.0).show(ui,|ui|{ui.label(preview(&import.import));});
                    ui.label("Replace the current run with this game? The current run is retained in the backup.");
                    accept=ui.button("Confirm replacement").clicked();
                }
                Transfer::Export(export)=>{
                    ui.heading("Export web save");
                    ui.label("Copy this export to a web game or a separate local text file.");
                    ScrollArea::vertical().max_height(220.0).show(ui,|ui|{
                        let mut text=export.data.as_str();
                        ui.add(egui::TextEdit::multiline(&mut text).desired_rows(6).desired_width(f32::INFINITY));
                    });
                    if ui.button("Copy export").clicked(){ctx.copy_text(export.data.clone());}
                    ScrollArea::vertical().id_salt("export-notices").max_height(170.0).show(ui,|ui|{for notice in &export.notices {ui.label(notice.to_string());}});
                }
            }
            if let Some(error)=&self.error {ui.colored_label(ui.visuals().error_fg_color,error);}
            cancel=ui.button("Close / cancel").clicked();
        });
        if cancel || modal.should_close() {
            self.web_transfer = None;
            return;
        }
        if parse {
            let text = match &self.web_transfer {
                Some(Transfer::Import(text)) => text.clone(),
                _ => return,
            };
            self.preview_web_import(&text);
        } else if accept {
            self.commit_web_import();
        }
    }
}
