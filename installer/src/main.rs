#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

const APP_EXE: &[u8] = include_bytes!("../../target/release/mindgrid.exe");
const LICENSE_TXT: &[u8] = include_bytes!("../../LICENSE");
const README_MD: &[u8] = include_bytes!("../../README.md");
const THIRD_PARTY_LICENSES_MD: &[u8] = include_bytes!("../../THIRD_PARTY_LICENSES.md");

// Versionsmetadaten: direkt aus der Crate-Version des Installers beziehen,
// damit sie beim Release nicht mehr manuell nachgezogen werden muessen.
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL_REG_KEY: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\MindGrid";
const LEGACY_UNINSTALL_REG_KEY: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\T2Notes";

#[derive(PartialEq, Eq)]
enum SetupStage {
    Configure,
    Completed,
    ConfirmUninstall,
    Uninstalled,
}

struct SetupApp {
    stage: SetupStage,
    install_dir: String,
    create_desktop_shortcut: bool,
    create_startmenu_shortcut: bool,
    register_uninstall: bool,
    launch_after_install: bool,
    error_msg: Option<String>,
    status_log: Vec<String>,
    pending_self_delete: Option<(PathBuf, PathBuf)>,
}

impl SetupApp {
    fn new(uninstall_mode: bool) -> Self {
        let default_dir = if uninstall_mode {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_else(default_install_dir)
        } else {
            default_install_dir()
        };

        Self {
            stage: if uninstall_mode {
                SetupStage::ConfirmUninstall
            } else {
                SetupStage::Configure
            },
            install_dir: default_dir.to_string_lossy().to_string(),
            create_desktop_shortcut: true,
            create_startmenu_shortcut: true,
            register_uninstall: true,
            launch_after_install: true,
            error_msg: None,
            status_log: Vec::new(),
            pending_self_delete: None,
        }
    }

    fn run_install(&mut self) {
        self.error_msg = None;
        self.status_log.clear();

        let target_dir = PathBuf::from(self.install_dir.trim());
        if target_dir.as_os_str().is_empty() {
            self.error_msg = Some("Bitte ein gültiges Installationsverzeichnis angeben.".into());
            return;
        }

        if let Err(e) = fs::create_dir_all(&target_dir) {
            self.error_msg = Some(format!(
                "Zielordner konnte nicht erstellt werden ({}): {e}",
                target_dir.display()
            ));
            return;
        }

        let exe_path = target_dir.join("mindgrid.exe");
        if let Err(e) = fs::write(&exe_path, APP_EXE) {
            self.error_msg = Some(format!("mindgrid.exe konnte nicht geschrieben werden: {e}"));
            return;
        }
        self.status_log
            .push(format!("✔ Installiert: {}", exe_path.display()));

        let _ = fs::write(target_dir.join("LICENSE.txt"), LICENSE_TXT);
        let _ = fs::write(target_dir.join("README.md"), README_MD);
        let _ = fs::write(
            target_dir.join("THIRD_PARTY_LICENSES.md"),
            THIRD_PARTY_LICENSES_MD,
        );

        let uninstall_exe = target_dir.join("uninstall.exe");
        if let Ok(current_exe) = std::env::current_exe() {
            if current_exe != uninstall_exe {
                if let Err(e) = fs::copy(&current_exe, &uninstall_exe) {
                    self.status_log.push(format!(
                        "⚠ Deinstallationsprogramm konnte nicht kopiert werden: {e}"
                    ));
                }
            }
        }

        if self.create_desktop_shortcut {
            if let Some(desktop) = desktop_dir() {
                let lnk = desktop.join("MindGrid.lnk");
                if let Err(e) = create_shortcut(&lnk, &exe_path, &target_dir) {
                    self.status_log.push(format!("⚠ Desktop-Verknüpfung: {e}"));
                } else {
                    self.status_log
                        .push("✔ Desktop-Verknüpfung erstellt".to_string());
                }
            }
        }

        if self.create_startmenu_shortcut {
            if let Some(sm) = start_menu_programs_dir() {
                let lnk = sm.join("MindGrid.lnk");
                if let Err(e) = create_shortcut(&lnk, &exe_path, &target_dir) {
                    self.status_log.push(format!("⚠ Startmenü-Eintrag: {e}"));
                } else {
                    self.status_log
                        .push("✔ Startmenü-Eintrag erstellt".to_string());
                }
            }
        }

        if self.register_uninstall {
            if let Err(e) = register_in_windows(&target_dir, &exe_path, &uninstall_exe) {
                self.status_log
                    .push(format!("⚠ Windows-Registrierung: {e}"));
            } else {
                self.status_log
                    .push("✔ In Windows Apps & Features registriert".to_string());
            }
        }

        self.stage = SetupStage::Completed;
    }

    fn run_uninstall(&mut self) {
        self.error_msg = None;
        self.status_log.clear();
        let target_dir = PathBuf::from(self.install_dir.trim());

        if let Err(e) = remove_file_if_exists(&target_dir.join("mindgrid.exe")) {
            self.error_msg = Some(format!(
                "mindgrid.exe konnte nicht entfernt werden (bitte MindGrid zuerst schließen): {e}"
            ));
            return;
        }
        let _ = remove_file_if_exists(&target_dir.join("LICENSE.txt"));
        let _ = remove_file_if_exists(&target_dir.join("README.md"));
        self.status_log.push("✔ Programmdateien entfernt".into());

        if let Some(desktop) = desktop_dir() {
            let _ = remove_file_if_exists(&desktop.join("MindGrid.lnk"));
        }
        if let Some(sm) = start_menu_programs_dir() {
            let _ = remove_file_if_exists(&sm.join("MindGrid.lnk"));
        }
        self.status_log.push("✔ Verknüpfungen entfernt".into());

        let _ = Command::new("reg.exe")
            .args(["delete", UNINSTALL_REG_KEY, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let _ = Command::new("reg.exe")
            .args(["delete", LEGACY_UNINSTALL_REG_KEY, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        self.status_log.push("✔ Windows-Eintrag entfernt".into());

        // Defer self-deletion until the uninstall window actually closes.
        let uninstall_exe = target_dir.join("uninstall.exe");
        self.pending_self_delete = Some((uninstall_exe, target_dir));

        self.stage = SetupStage::Uninstalled;
    }

    fn trigger_self_delete(&mut self) {
        if let Some((uninstall_exe, target_dir)) = self.pending_self_delete.take() {
            let cmd_str = format!(
                "ping 127.0.0.1 -n 3 > nul & del /f /q \"{}\" & rmdir \"{}\"",
                uninstall_exe.display(),
                target_dir.display()
            );
            let _ = Command::new("cmd.exe")
                .args(["/C", &cmd_str])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
    }
}

fn remove_file_if_exists(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let bg = Color32::from_rgb(15, 23, 42);
        let card = Color32::from_rgb(30, 41, 59);
        let border = Color32::from_rgb(51, 65, 85);
        let accent = Color32::from_rgb(99, 102, 241);
        let text_primary = Color32::from_rgb(241, 245, 249);
        let text_muted = Color32::from_rgb(148, 163, 184);

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = bg;
        visuals.window_fill = card;
        visuals.widgets.inactive.bg_fill = card;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
        ctx.set_visuals(visuals);

        egui::CentralPanel::default()
            .frame(Frame::new().fill(bg).inner_margin(Margin::same(24)))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("✦ MindGrid Setup (Windows 11 x64)")
                        .size(22.0)
                        .strong()
                        .color(accent),
                );
                ui.label(
                    RichText::new(format!(
                        "Version {APP_VERSION} • Ersteller: CHFDev (Christian Franke) • Open Source (MIT)"
                    ))
                    .size(13.0)
                    .color(text_muted),
                );
                ui.add_space(16.0);

                Frame::new()
                    .fill(card)
                    .stroke(Stroke::new(1.0_f32, border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| match self.stage {
                        SetupStage::Configure => {
                            ui.label(
                                RichText::new("Installationsverzeichnis")
                                    .strong()
                                    .color(text_primary),
                            );
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.install_dir)
                                        .desired_width(410.0),
                                );
                                if ui.button("📂 Durchsuchen...").clicked() {
                                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                        self.install_dir = folder.to_string_lossy().to_string();
                                    }
                                }
                            });

                            ui.add_space(14.0);
                            ui.label(RichText::new("Optionen").strong().color(text_primary));
                            ui.add_space(4.0);
                            ui.checkbox(
                                &mut self.create_desktop_shortcut,
                                "Desktop-Verknüpfung erstellen",
                            );
                            ui.checkbox(
                                &mut self.create_startmenu_shortcut,
                                "Startmenü-Eintrag erstellen",
                            );
                            ui.checkbox(
                                &mut self.register_uninstall,
                                "In Windows Apps & Features registrieren (Deinstallation)",
                            );
                            ui.checkbox(
                                &mut self.launch_after_install,
                                "MindGrid nach der Installation starten",
                            );

                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(
                                    "Hinweis: Ihre Notizen und Datenbank-Einstellungen bleiben im Benutzerprofil bzw. auf Ihrem Netzlaufwerk erhalten.",
                                )
                                .size(12.0)
                                .color(text_muted),
                            );
                        }
                        SetupStage::Completed => {
                            ui.label(
                                RichText::new("✔ Installation erfolgreich abgeschlossen!")
                                    .size(17.0)
                                    .strong()
                                    .color(Color32::from_rgb(74, 222, 128)),
                            );
                            ui.add_space(10.0);
                            for line in &self.status_log {
                                ui.label(RichText::new(line).color(text_primary));
                            }
                        }
                        SetupStage::ConfirmUninstall => {
                            ui.label(
                                RichText::new("MindGrid deinstallieren?")
                                    .size(17.0)
                                    .strong()
                                    .color(text_primary),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "Programmdateien in '{}' sowie Verknüpfungen werden entfernt. Ihre gespeicherten Notizen bleiben erhalten.",
                                    self.install_dir
                                ))
                                .color(text_muted),
                            );
                        }
                        SetupStage::Uninstalled => {
                            ui.label(
                                RichText::new("✔ MindGrid wurde deinstalliert.")
                                    .size(17.0)
                                    .strong()
                                    .color(Color32::from_rgb(74, 222, 128)),
                            );
                            ui.add_space(10.0);
                            for line in &self.status_log {
                                ui.label(RichText::new(line).color(text_primary));
                            }
                        }
                    });

                if let Some(err) = &self.error_msg {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(err).color(Color32::from_rgb(248, 113, 113)),
                    );
                }

                ui.add_space(18.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    match self.stage {
                        SetupStage::Configure => {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("⬇ Jetzt installieren")
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(accent),
                                )
                                .clicked()
                            {
                                self.run_install();
                            }
                            if ui.button("Abbrechen").clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        SetupStage::Completed => {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Fertigstellen")
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(accent),
                                )
                                .clicked()
                            {
                                if self.launch_after_install {
                                    let exe = PathBuf::from(self.install_dir.trim())
                                        .join("mindgrid.exe");
                                    let _ = Command::new(exe).spawn();
                                }
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        SetupStage::ConfirmUninstall => {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("🗑 Deinstallieren")
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(220, 38, 38)),
                                )
                                .clicked()
                            {
                                self.run_uninstall();
                            }
                            if ui.button("Abbrechen").clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        SetupStage::Uninstalled => {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Schließen")
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(accent),
                                )
                                .clicked()
                            {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    }
                });
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.trigger_self_delete();
    }
}

fn default_install_dir() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local_app_data)
            .join("Programs")
            .join("MindGrid")
    } else {
        PathBuf::from(r"C:\Program Files\MindGrid")
    }
}

fn desktop_dir() -> Option<PathBuf> {
    std::env::var("USERPROFILE")
        .ok()
        .map(|u| PathBuf::from(u).join("Desktop"))
}

fn start_menu_programs_dir() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|a| {
        PathBuf::from(a)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
    })
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path, work_dir: &Path) -> Result<(), String> {
    let ps_script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut('{}'); \
         $s.TargetPath = '{}'; \
         $s.WorkingDirectory = '{}'; \
         $s.Description = 'MindGrid – Modernes Notizbuch'; \
         $s.Save()",
        lnk_path.display().to_string().replace('\'', "''"),
        target_exe.display().to_string().replace('\'', "''"),
        work_dir.display().to_string().replace('\'', "''"),
    );

    let out = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &ps_script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("PowerShell-Aufruf fehlgeschlagen: {e}"))?;

    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn register_in_windows(
    install_dir: &Path,
    exe_path: &Path,
    uninstall_exe: &Path,
) -> Result<(), String> {
    let uninstall_cmd = format!("\"{}\" --uninstall", uninstall_exe.display());
    let entries = [
        ("DisplayName", "MindGrid"),
        ("DisplayVersion", APP_VERSION),
        ("Publisher", "CHFDev (Christian Franke)"),
        ("InstallLocation", &install_dir.to_string_lossy()),
        ("DisplayIcon", &exe_path.to_string_lossy()),
        ("UninstallString", &uninstall_cmd),
        ("NoModify", "1"),
        ("NoRepair", "1"),
    ];

    for (name, val) in entries {
        let reg_type = if name == "NoModify" || name == "NoRepair" {
            "REG_DWORD"
        } else {
            "REG_SZ"
        };
        let out = Command::new("reg.exe")
            .args([
                "add",
                UNINSTALL_REG_KEY,
                "/v",
                name,
                "/t",
                reg_type,
                "/d",
                val,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("reg.exe fehlgeschlagen: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
    }
    Ok(())
}

fn configure_windows_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let font_candidates = [
        ("segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("segoe_emoji", r"C:\Windows\Fonts\seguiemj.ttf"),
        ("segoe_symbol", r"C:\Windows\Fonts\seguisym.ttf"),
    ];
    let mut prop_idx = 0usize;
    for (name, path) in font_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), egui::FontData::from_owned(bytes).into());
            if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                family.insert(prop_idx, name.to_owned());
                prop_idx += 1;
            }
        }
    }
    ctx.set_fonts(fonts);
}

fn load_app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")).ok()
}

fn main() -> eframe::Result<()> {
    let uninstall_mode = std::env::args().any(|a| a == "--uninstall");
    let title = if uninstall_mode {
        "MindGrid Deinstallation"
    } else {
        "MindGrid Setup (x64)"
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size([600.0, 420.0])
        .with_resizable(false);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            configure_windows_fonts(&cc.egui_ctx);
            Ok(Box::new(SetupApp::new(uninstall_mode)))
        }),
    )
}
