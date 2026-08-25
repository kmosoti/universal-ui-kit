use eframe::egui;
use ui_kernel::Kernel;
use ui_protocol::Command;

#[derive(Default)]
struct DevtoolsApp {
    kernel: Kernel,
}

impl eframe::App for DevtoolsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Universal UI Kit · Native Devtools");
            ui.label("egui is an engineering adapter over the same renderer-independent kernel.");
            ui.separator();

            let snapshot = self.kernel.snapshot().clone();
            ui.horizontal(|ui| {
                if ui.button("Advance state").clicked() {
                    self.kernel.dispatch(Command::Increment { amount: 1 });
                }
                if ui.button("Reset").clicked() {
                    self.kernel.dispatch(Command::Reset);
                }
                if ui.button("Toggle motion policy").clicked() {
                    self.kernel.dispatch(Command::ToggleMotion);
                }
            });

            ui.add_space(12.0);
            egui::Grid::new("kernel-state")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Counter");
                    ui.monospace(snapshot.counter.to_string());
                    ui.end_row();

                    ui.label("Revision");
                    ui.monospace(snapshot.revision.to_string());
                    ui.end_row();

                    ui.label("Reduced motion");
                    ui.monospace(snapshot.reduced_motion.to_string());
                    ui.end_row();
                });

            ui.add_space(16.0);
            ui.weak("No timer requests repaint. The app sleeps when input and state are idle.");
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Universal UI Devtools",
        options,
        Box::new(|_creation_context| Ok(Box::<DevtoolsApp>::default())),
    )
}
