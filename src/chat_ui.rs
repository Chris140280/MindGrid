//! UI des Team-Chats: Verbindungs-Karte, Kanal-/DM-Sidebar, Nachrichtenliste,
//! Eingabezeile mit Emoji-Picker und Anhangsversand.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Key, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, Vec2,
};
use std::collections::HashMap;
use std::net::SocketAddr;

use crate::chat::{
    discover_hosts, start_server, ChatAttachment, ChatChannel, ChatClient, ChatMessage, ChatTarget,
    ChatUser, ClientEvent, ClientMsg, EMOJI_CATEGORIES, MAX_SAFE_LINE_BYTES,
};
use crate::config::app_data_dir;
use crate::icons::{paint_ui_icon, UiIcon};
use crate::theme::ThemePalette;
use crate::ui::{draw_ui_icon, icon_only_button, MindGridApp};

/// Lebenszyklus der Chat-Verbindung aus UI-Sicht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatMode {
    Disconnected,
    Connecting,
    Connected,
}

/// Anhang, der mit der nächsten Nachricht versendet wird.
pub struct PendingChatAttachment {
    pub name: String,
    pub data: Vec<u8>,
}

/// Gesamter UI-Zustand des Chats.
pub struct ChatState {
    pub mode: ChatMode,
    pub status: Option<String>,
    pub is_hosting: bool,
    pub user_id: i64,
    pub users: Vec<ChatUser>,
    pub channels: Vec<ChatChannel>,
    pub messages: Vec<ChatMessage>,
    pub active: Option<ChatTarget>,
    pub unread: HashMap<String, usize>,
    pub input: String,
    pub pending_attachment: Option<PendingChatAttachment>,
    pub emoji_open: bool,
    pub emoji_category: usize,
    pub show_new_channel: bool,
    pub new_channel_name: String,
    pub username: String,
    pub password: String,
    pub display_name: String,
    pub register_mode: bool,
    pub auth_error: Option<String>,
    pub host_addr: String,
    pub discovered: Vec<String>,
    pub discovering: bool,
}

impl Default for ChatState {
    fn default() -> Self {
        Self {
            mode: ChatMode::Disconnected,
            status: None,
            is_hosting: false,
            user_id: 0,
            users: Vec::new(),
            channels: Vec::new(),
            messages: Vec::new(),
            active: None,
            unread: HashMap::new(),
            input: String::new(),
            pending_attachment: None,
            emoji_open: false,
            emoji_category: 0,
            show_new_channel: false,
            new_channel_name: String::new(),
            username: String::new(),
            password: String::new(),
            display_name: String::new(),
            register_mode: false,
            auth_error: None,
            host_addr: String::new(),
            discovered: Vec::new(),
            discovering: false,
        }
    }
}

impl ChatState {
    /// Anzeigename eines Benutzers (mit Fallback auf die ID).
    fn display_of(&self, user_id: i64) -> String {
        self.users
            .iter()
            .find(|u| u.id == user_id)
            .map(|u| u.display.clone())
            .unwrap_or_else(|| format!("Benutzer {user_id}"))
    }

    /// Namen eines Chat-Ziels für Kopfzeile und Sidebar.
    fn target_name(&self, target: &ChatTarget) -> String {
        match target {
            ChatTarget::Channel(id) => self
                .channels
                .iter()
                .find(|c| c.id == *id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Kanal".to_owned()),
            ChatTarget::Direct(..) => match target.other_user(self.user_id) {
                // Das Paar ist normalisiert (aufsteigend) — das Gegenüber
                // ist also nicht zwangsläufig das zweite Element.
                Some(other) => self.display_of(other),
                None => "Direktnachricht".to_owned(),
            },
        }
    }

    /// Markiert die aktive Unterhaltung als gelesen.
    fn mark_read(&mut self, target: &ChatTarget) {
        self.unread.remove(&target.key());
    }
}

impl MindGridApp {
    /// Startet den Chat als Host und verbindet die eigene UI per Loopback.
    pub fn chat_start_hosting(&mut self) {
        if self.chat_state.is_hosting {
            // Server läuft noch (z. B. nach einem Verbindungsverlust der
            // Loopback-Verbindung) — dann nur neu verbinden, nicht erneut
            // starten.
            if self.chat_client.is_none() {
                let port = self.config.chat_port;
                let loopback: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
                self.chat_connect_to(loopback);
            }
            return;
        }
        let port = self.config.chat_port;
        let db_path = app_data_dir().join("mindgrid-chat.db");
        match start_server(port, &db_path) {
            Ok(handle) => {
                self.chat_server = Some(handle);
                self.chat_state.is_hosting = true;
                let loopback: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
                self.chat_connect_to(loopback);
                self.chat_state.status = Some(format!(
                    "Host aktiv auf Port {port} — andere Clients können sich jetzt verbinden."
                ));
            }
            Err(e) => {
                self.chat_state.status = Some(e.clone());
                self.set_status(e, true);
            }
        }
    }

    /// Verbindet die Chat-UI mit einem Host (IP:Port aus dem Eingabefeld).
    pub fn chat_connect_input(&mut self) {
        let raw = self.chat_state.host_addr.trim().to_owned();
        if raw.is_empty() {
            self.chat_state.auth_error =
                Some("Bitte Host-Adresse eingeben (z. B. 192.168.1.20).".to_owned());
            return;
        }
        let with_port = if raw.contains(':') {
            raw.clone()
        } else {
            format!("{}:{}", raw, self.config.chat_port)
        };
        match with_port.parse::<SocketAddr>() {
            Ok(addr) => {
                self.config.chat_last_host = raw;
                self.save_config_with_status();
                self.chat_connect_to(addr);
            }
            Err(_) => {
                self.chat_state.auth_error = Some(
                    "Ungültige Adresse — Format: IP:Port (z. B. 192.168.1.20:48765).".to_owned(),
                );
            }
        }
    }

    /// Baut die TCP-Verbindung auf und sendet Hello.
    fn chat_connect_to(&mut self, addr: SocketAddr) {
        match ChatClient::connect(addr) {
            Ok(client) => {
                self.chat_client = Some(client);
                self.chat_state.mode = ChatMode::Connecting;
                self.chat_state.auth_error = None;
                self.chat_state.status = Some("Verbinde mit Host...".to_owned());
            }
            Err(e) => {
                self.chat_state.auth_error = Some(e);
            }
        }
    }

    /// Sendet die Anmeldedaten (Login oder Registrierung).
    pub fn chat_submit_auth(&mut self) {
        let username = self.chat_state.username.trim().to_owned();
        let password = self.chat_state.password.clone();
        let display = self.chat_state.display_name.trim().to_owned();
        if username.is_empty() || password.is_empty() {
            self.chat_state.auth_error =
                Some("Bitte Benutzername und Passwort eingeben.".to_owned());
            return;
        }
        let Some(client) = &self.chat_client else {
            self.chat_state.auth_error = Some("Keine Verbindung zum Host.".to_owned());
            return;
        };
        let msg = if self.chat_state.register_mode {
            ClientMsg::Register {
                username,
                password,
                display,
            }
        } else {
            ClientMsg::Login { username, password }
        };
        if let Err(e) = client.send(&msg) {
            self.chat_state.auth_error = Some(e);
        } else {
            self.chat_state.auth_error = None;
        }
    }

    /// Trennt Client und (falls aktiv) den Host.
    pub fn chat_disconnect(&mut self) {
        if let Some(client) = self.chat_client.take() {
            client.shutdown();
        }
        if let Some(mut server) = self.chat_server.take() {
            server.shutdown();
        }
        self.chat_state = ChatState {
            mode: ChatMode::Disconnected,
            is_hosting: false,
            host_addr: self.chat_state.host_addr.clone(),
            username: self.chat_state.username.clone(),
            discovered: std::mem::take(&mut self.chat_state.discovered),
            ..ChatState::default()
        };
    }

    /// Wählt eine Unterhaltung an und lädt deren Verlauf.
    pub fn chat_select(&mut self, target: ChatTarget) {
        if self.chat_state.active == Some(target) {
            self.chat_state.mark_read(&target);
            return;
        }
        self.chat_state.active = Some(target);
        self.chat_state.messages.clear();
        self.chat_state.mark_read(&target);
        self.chat_state.emoji_open = false;
        if let Some(client) = &self.chat_client {
            let msg = match target {
                ChatTarget::Channel(id) => ClientMsg::LoadChannel { channel_id: id },
                ChatTarget::Direct(..) => ClientMsg::LoadDirect {
                    // Gegenüber über die normalisierte Paar-Logik bestimmen,
                    // nicht einfach das zweite Element nehmen.
                    other_user: target
                        .other_user(self.chat_state.user_id)
                        .unwrap_or(self.chat_state.user_id),
                },
            };
            let _ = client.send(&msg);
        }
    }

    /// Sendet die aktuelle Eingabe (mit optionalem Anhang).
    pub fn chat_send_current(&mut self) {
        let body = self.chat_state.input.trim().to_owned();
        let Some(active) = self.chat_state.active else {
            return;
        };
        let pending = self.chat_state.pending_attachment.take();
        let attachment = pending
            .as_ref()
            .map(|p| ChatAttachment::from_bytes(p.name.clone(), &p.data));
        if body.is_empty() && attachment.is_none() {
            // Nichts zu senden: vormerkten Anhang zurücklegen statt verwerfen.
            self.chat_state.pending_attachment = pending;
            return;
        }
        let msg = match active {
            ChatTarget::Channel(id) => ClientMsg::SendChannel {
                channel_id: id,
                body,
                attachment,
            },
            ChatTarget::Direct(..) => ClientMsg::SendDirect {
                // Gegenüber über die normalisierte Paar-Logik bestimmen —
                // nicht einfach das zweite Element des Paars nehmen.
                to_user: active
                    .other_user(self.chat_state.user_id)
                    .unwrap_or(self.chat_state.user_id),
                body,
                attachment,
            },
        };
        // Base64 bläht den Anhang um 4/3 auf — das Protokoll-Limit gilt für
        // die kodierte Zeile. Lieber hier mit deutscher Meldung ablehnen,
        // statt dass der Host die Verbindung abbricht.
        let too_big = serde_json::to_string(&msg)
            .map(|l| l.len() + 1 > MAX_SAFE_LINE_BYTES)
            .unwrap_or(true);
        if too_big {
            self.set_status(
                "Nachricht ist zu groß (Limit 8 MB inkl. Anhang) und wurde nicht gesendet.",
                true,
            );
            // Anhang zurücklegen, Text bleibt im Eingabefeld erhalten.
            self.chat_state.pending_attachment = pending;
            return;
        }
        let Some(client) = &self.chat_client else {
            // Keine Verbindung: Anhang zurücklegen und Text behalten, damit
            // beim erneuten Verbinden nichts stillschweigend verloren geht.
            self.chat_state.pending_attachment = pending;
            self.set_status("Nicht verbunden — Nachricht nicht gesendet.", true);
            return;
        };
        if let Err(e) = client.send(&msg) {
            self.set_status(e.clone(), true);
            self.chat_state.status = Some(e);
            // Sendeversuch fehlgeschlagen: Anhang zurücklegen, Text behalten.
            self.chat_state.pending_attachment = pending;
            return;
        }
        self.chat_state.input.clear();
    }

    /// Anhängen-Auswahl: Datei lesen, Größenlimit prüfen, vormerken.
    pub fn chat_pick_attachment(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Anhang auswählen")
            .pick_file()
        {
            match std::fs::read(&path) {
                Ok(data) => {
                    // Base64 bläht die Daten um 4/3 auf — das Protokoll-Limit
                    // gilt für die kodierte Zeile, nicht für die Rohdaten.
                    let b64_len = data.len().div_ceil(3) * 4;
                    if b64_len > MAX_SAFE_LINE_BYTES {
                        self.set_status(
                            "Anhang ist zu groß: Base64-kodiert würde er das Limit von 8 MB überschreiten (max. ca. 6 MB Rohdatei).",
                            true,
                        );
                        return;
                    }
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "anhang.bin".to_owned());
                    self.chat_state.pending_attachment = Some(PendingChatAttachment { name, data });
                }
                Err(e) => self.set_status(format!("Datei konnte nicht gelesen werden: {e}"), true),
            }
        }
    }

    /// Speichert den Anhang einer Nachricht über einen Dateidialog.
    pub fn chat_save_attachment(&mut self, msg: &ChatMessage) {
        let Some(att) = msg.attachment.clone() else {
            return;
        };
        // Leerer data_b64 = in der History nur Metadaten angekommen
        // (Byte-Budget der History-Zeile) — nichts zum Speichern.
        if att.data_b64.is_empty() {
            self.set_status(
                "Anhang wurde nicht mitgeladen (Größenlimit des Verlaufs) und kann nicht gespeichert werden.",
                true,
            );
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(&att.name)
            .set_title("Anhang speichern unter")
            .save_file()
        else {
            return;
        };
        match att.data() {
            Ok(data) => match std::fs::write(&path, &data) {
                Ok(_) => self.set_status(format!("Anhang gespeichert: {}", path.display()), false),
                Err(e) => {
                    self.set_status(format!("Anhang konnte nicht gespeichert werden: {e}"), true)
                }
            },
            Err(e) => self.set_status(e, true),
        }
    }

    /// Sucht per UDP-Broadcast nach Chat-Hosts im lokalen Netz.
    pub fn chat_discover(&mut self) {
        if self.chat_state.discovering {
            return;
        }
        self.chat_state.discovering = true;
        self.chat_state.discovered.clear();
        // Discovery im Kurzzeit-Thread, damit die UI nicht blockiert; das
        // Ergebnis kommt über einen Empfänger, der im nächsten Frame gepollt wird.
        let (tx, rx) = std::sync::mpsc::channel::<Vec<String>>();
        self.chat_discovery_rx = Some(rx);
        std::thread::Builder::new()
            .name("chat-discover".into())
            .spawn(move || {
                let hosts = discover_hosts(std::time::Duration::from_millis(1200));
                let _ = tx.send(hosts);
            })
            .ok();
    }

    /// Nimmt Discovery-Ergebnisse und Chat-Events vom Netz entgegen.
    pub fn chat_poll(&mut self, ctx: &egui::Context) {
        // Discovery-Ergebnis (Kurzzeit-Kanal) einsammeln.
        if self.chat_discovery_rx.is_some() {
            let rx = self.chat_discovery_rx.take().unwrap();
            match rx.try_recv() {
                Ok(hosts) => {
                    self.chat_state.discovering = false;
                    self.chat_state.discovered = hosts;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.chat_discovery_rx = Some(rx);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.chat_state.discovering = false;
                }
            }
        }
        // Chat-Events: Client vorübergehend aus dem App-Zustand nehmen, damit
        // die Event-Behandlung frei auf self zugreifen kann.
        let Some(client) = self.chat_client.take() else {
            return;
        };
        let mut events = Vec::new();
        let mut alive = true;
        let mut disconnect_seen = false;
        loop {
            match client.events.try_recv() {
                Ok(event) => {
                    if matches!(event, ClientEvent::Disconnected(_)) {
                        disconnect_seen = true;
                    }
                    events.push(event);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    alive = false;
                    break;
                }
            }
        }
        // Client nur zurücklegen, wenn kein Disconnect ihn beendet hat.
        if alive && !disconnect_seen {
            self.chat_client = Some(client);
        }
        if !events.is_empty() {
            for event in events {
                self.chat_handle_event(event);
            }
            ctx.request_repaint();
        }
        if !alive && !disconnect_seen {
            self.chat_handle_event(ClientEvent::Disconnected(
                "Verbindung zum Host getrennt.".to_owned(),
            ));
        }
    }

    /// Wendet ein Client-Event auf den Chat-Zustand an.
    fn chat_handle_event(&mut self, event: ClientEvent) {
        match event {
            ClientEvent::Connected => {
                if self.chat_state.mode == ChatMode::Connecting {
                    self.chat_state.status =
                        Some("Verbunden — bitte anmelden oder registrieren.".to_owned());
                }
            }
            ClientEvent::AuthOk {
                user_id,
                users,
                channels,
            } => {
                self.chat_state.mode = ChatMode::Connected;
                self.chat_state.user_id = user_id;
                self.chat_state.users = users;
                self.chat_state.channels = channels;
                self.chat_state.auth_error = None;
                self.chat_state.status = Some(format!(
                    "Angemeldet als {}.",
                    self.chat_state.display_of(user_id)
                ));
                // Standard-Unterhaltung öffnen: erster Kanal.
                if let Some(first) = self.chat_state.channels.first().cloned() {
                    let target = ChatTarget::Channel(first.id);
                    self.chat_state.active = Some(target);
                    if let Some(client) = &self.chat_client {
                        let _ = client.send(&ClientMsg::LoadChannel {
                            channel_id: first.id,
                        });
                    }
                }
            }
            ClientEvent::AuthError(reason) => {
                self.chat_state.auth_error = Some(reason);
            }
            ClientEvent::Message(m) => {
                let target = m.target;
                if self.chat_state.active == Some(target) {
                    self.chat_state.messages.push(m);
                    self.chat_state.mark_read(&target);
                } else if m.sender_id != self.chat_state.user_id {
                    // Eigene Nachrichten (z. B. Echo des Hosts) erhöhen
                    // den Unread-Zähler nicht.
                    *self.chat_state.unread.entry(target.key()).or_insert(0) += 1;
                }
            }
            ClientEvent::History { target, messages } => {
                if self.chat_state.active == Some(target) {
                    self.chat_state.messages = messages;
                }
            }
            ClientEvent::ChannelCreated(channel) => {
                if !self.chat_state.channels.iter().any(|c| c.id == channel.id) {
                    self.chat_state.channels.push(channel);
                }
            }
            ClientEvent::UserOnline { user_id, online } => {
                for u in &mut self.chat_state.users {
                    if u.id == user_id {
                        u.online = online;
                    }
                }
            }
            ClientEvent::Disconnected(reason) => {
                let was_connected = self.chat_state.mode == ChatMode::Connected;
                self.chat_client = None;
                // Der Host-Server läuft bewusst WEITER: Ein Disconnect der
                // (Loopback-)Verbindung darf nicht den gesamten Server
                // stoppen — beendet ist nur diese eine Verbindung. Gestoppt
                // wird der Server weiterhin explizit über "Chat verlassen".
                let is_hosting = self.chat_state.is_hosting;
                let host_addr = self.chat_state.host_addr.clone();
                let username = self.chat_state.username.clone();
                let status = if is_hosting {
                    format!(
                        "{reason} Der Host läuft auf Port {} weiter — du kannst dich neu verbinden.",
                        self.config.chat_port
                    )
                } else {
                    reason
                };
                self.chat_state = ChatState {
                    mode: ChatMode::Disconnected,
                    is_hosting,
                    host_addr,
                    username,
                    status: Some(status),
                    ..ChatState::default()
                };
                if was_connected {
                    self.set_status("Chat-Verbindung getrennt.", true);
                }
            }
            ClientEvent::Error(reason) => {
                self.chat_state.status = Some(reason);
            }
        }
    }

    /// Rendert die komplette Chat-Ansicht.
    pub fn render_chat_view(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if self.chat_state.mode == ChatMode::Connected {
            egui::SidePanel::left("chat_sidebar")
                .frame(
                    Frame::new()
                        .fill(p.bg_sidebar)
                        .inner_margin(Margin::same(10)),
                )
                .show(ctx, |ui| {
                    self.render_chat_sidebar(ui, p);
                });
            egui::CentralPanel::default()
                .frame(Frame::new().fill(p.bg_main).inner_margin(Margin::same(0)))
                .show(ctx, |ui| {
                    self.render_chat_conversation(ui, p);
                });
        } else {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(p.bg_main).inner_margin(Margin::same(22)))
                .show(ctx, |ui| {
                    self.render_chat_connect_card(ui, p);
                });
        }
        self.render_chat_emoji_picker(ctx, p);
    }

    /// Verbindungs-/Anmeldekarte, solange keine Session besteht.
    fn render_chat_connect_card(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            draw_ui_icon(ui, 44.0, UiIcon::MessageCircle, Some(p.accent));
            ui.add_space(10.0);
            ui.label(
                RichText::new("Team-Chat")
                    .size(22.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Chatte mit deinem Team im lokalen Netzwerk: Kanäle, Direktnachrichten,\nEmojis und Anhänge. Ein Client übernimmt die Host-Rolle.",
                )
                .size(13.0)
                .color(p.text_muted),
            );
            ui.add_space(16.0);

            let card_width = 440.0;
            Frame::new()
                .fill(p.bg_card)
                .stroke(Stroke::new(1.0_f32, p.border_subtle))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(card_width);

                    // Port für Host und Client-Verbindungen.
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Port:").size(13.0).color(p.text_muted));
                        let mut port_str = self.config.chat_port.to_string();
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut port_str)
                                .desired_width(90.0)
                                .hint_text("48765"),
                        );
                        if resp.changed() {
                            if let Ok(v) = port_str.trim().parse::<u16>() {
                                self.config.chat_port = v;
                            }
                        }
                        if ui
                            .button(RichText::new("Als Host starten").strong())
                            .on_hover_text("Chat-Server auf diesem Rechner starten")
                            .clicked()
                        {
                            self.chat_start_hosting();
                        }
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    // Host-Adresse für Clients.
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Host:").size(13.0).color(p.text_muted));
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.chat_state.host_addr)
                                .desired_width(180.0)
                                .hint_text("z. B. 192.168.1.20"),
                        );
                        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        if enter && self.chat_state.mode == ChatMode::Disconnected {
                            self.chat_connect_input();
                        }
                        if ui
                            .button("Suchen")
                            .on_hover_text("Chat-Hosts im lokalen Netzwerk suchen")
                            .clicked()
                        {
                            self.chat_discover();
                        }
                        if ui
                            .add(egui::Button::new(RichText::new("Verbinden").strong()))
                            .clicked()
                        {
                            self.chat_connect_input();
                        }
                    });
                    if self.chat_state.discovering {
                        ui.label(
                            RichText::new("Suche nach Hosts...")
                                .size(12.0)
                                .color(p.text_muted),
                        );
                    }
                    for host in self.chat_state.discovered.clone() {
                        ui.horizontal(|ui| {
                            draw_ui_icon(ui, 14.0, UiIcon::Database, Some(p.text_muted));
                            if ui
                                .link(RichText::new(host.clone()).size(12.5))
                                .on_hover_text("Diese Adresse übernehmen")
                                .clicked()
                            {
                                self.chat_state.host_addr = host;
                            }
                        });
                    }

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    // Benutzerkonto (wird auf dem Host verwaltet).
                    ui.label(
                        RichText::new(if self.chat_state.register_mode {
                            "Neues Benutzerkonto anlegen"
                        } else {
                            "Anmelden"
                        })
                        .size(13.5)
                        .strong()
                        .color(p.text_primary),
                    );
                    ui.add_space(6.0);
                    egui::Grid::new("chat_auth_grid")
                        .num_columns(2)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Benutzername:").size(13.0).color(p.text_muted));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.chat_state.username)
                                    .desired_width(240.0)
                                    .hint_text("z. B. anna"),
                            );
                            ui.end_row();
                            if self.chat_state.register_mode {
                                ui.label(
                                    RichText::new("Anzeigename:").size(13.0).color(p.text_muted),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.chat_state.display_name)
                                        .desired_width(240.0)
                                        .hint_text("optional, z. B. Anna M."),
                                );
                                ui.end_row();
                            }
                            ui.label(RichText::new("Passwort:").size(13.0).color(p.text_muted));
                            let pw_resp = ui.add(
                                egui::TextEdit::singleline(&mut self.chat_state.password)
                                    .password(true)
                                    .desired_width(240.0)
                                    .hint_text("mindestens 4 Zeichen"),
                            );
                            // Enter im Passwortfeld sendet die Anmeldung.
                            if pw_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                self.chat_submit_auth();
                            }
                            ui.end_row();
                        });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(egui::Button::new(RichText::new(if self.chat_state.register_mode {
                                "Registrieren"
                            } else {
                                "Anmelden"
                            })
                            .strong()))
                            .clicked()
                        {
                            self.chat_submit_auth();
                        }
                        if ui
                            .link(RichText::new(if self.chat_state.register_mode {
                                "Ich habe schon ein Konto — anmelden"
                            } else {
                                "Neu hier? Konto erstellen"
                            })
                            .size(12.0))
                            .clicked()
                        {
                            self.chat_state.register_mode = !self.chat_state.register_mode;
                            self.chat_state.auth_error = None;
                        }
                    });
                    if let Some(err) = &self.chat_state.auth_error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).size(12.5).color(p.danger));
                    }
                });

            if let Some(status) = &self.chat_state.status {
                ui.add_space(10.0);
                ui.label(RichText::new(status).size(12.5).color(p.text_muted));
            }
            if self.chat_state.mode == ChatMode::Connecting {
                ui.add_space(6.0);
                ui.spinner();
            }
        });
    }

    /// Linke Spalte: Kanäle, Mitglieder, Verbindungsstatus.
    fn render_chat_sidebar(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        ui.horizontal(|ui| {
            draw_ui_icon(ui, 18.0, UiIcon::MessageCircle, Some(p.accent));
            ui.label(
                RichText::new("Team-Chat")
                    .size(15.0)
                    .strong()
                    .color(p.text_primary),
            );
        });
        if let Some(status) = &self.chat_state.status {
            ui.label(RichText::new(status).size(11.5).color(p.text_muted));
        }
        ui.add_space(8.0);

        // Kanäle.
        ui.horizontal(|ui| {
            draw_ui_icon(ui, 15.0, UiIcon::Hash, Some(p.text_muted));
            ui.label(
                RichText::new("Kanäle")
                    .size(12.5)
                    .strong()
                    .color(p.text_muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_only_button(
                    ui,
                    p,
                    UiIcon::PlusNew,
                    13.0,
                    Vec2::splat(22.0),
                    Some(p.text_muted),
                    p.bg_hover,
                    "Neuen Kanal anlegen",
                )
                .clicked()
                {
                    self.chat_state.show_new_channel = !self.chat_state.show_new_channel;
                }
            });
        });
        if self.chat_state.show_new_channel {
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.chat_state.new_channel_name)
                        .desired_width(ui.available_width() - 30.0)
                        .hint_text("Kanalname"),
                );
                let submit = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if icon_only_button(
                    ui,
                    p,
                    UiIcon::Check,
                    13.0,
                    Vec2::splat(22.0),
                    Some(p.success),
                    p.bg_hover,
                    "Kanal erstellen",
                )
                .clicked()
                    || submit
                {
                    let name = self.chat_state.new_channel_name.trim().to_owned();
                    if !name.is_empty() {
                        if let Some(client) = &self.chat_client {
                            let _ = client.send(&ClientMsg::CreateChannel { name });
                        }
                    }
                    self.chat_state.new_channel_name.clear();
                    self.chat_state.show_new_channel = false;
                }
            });
        }
        let channels = self.chat_state.channels.clone();
        for channel in channels {
            let target = ChatTarget::Channel(channel.id);
            self.render_chat_conversation_row(ui, p, target, &channel.name, UiIcon::Hash);
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);

        // Direktnachrichten pro Benutzer.
        ui.horizontal(|ui| {
            draw_ui_icon(ui, 15.0, UiIcon::Users, Some(p.text_muted));
            ui.label(
                RichText::new("Direktnachrichten")
                    .size(12.5)
                    .strong()
                    .color(p.text_muted),
            );
        });
        let users = self.chat_state.users.clone();
        let me = self.chat_state.user_id;
        for user in users {
            if user.id == me {
                continue;
            }
            let target = ChatTarget::direct(me, user.id);
            let dot = if user.online { "● " } else { "○ " };
            self.render_chat_conversation_row(
                ui,
                p,
                target,
                &format!("{dot}{}", user.display),
                UiIcon::User,
            );
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            let role_label = if self.chat_state.is_hosting {
                format!("Host aktiv (Port {})", self.config.chat_port)
            } else {
                format!(
                    "Verbunden mit {}",
                    self.chat_client
                        .as_ref()
                        .map(|c| c.server_addr.to_string())
                        .unwrap_or_default()
                )
            };
            ui.label(RichText::new(role_label).size(11.0).color(p.text_muted));
            if ui
                .add(
                    egui::Button::new(RichText::new("Chat verlassen").size(12.0))
                        .corner_radius(CornerRadius::same(8)),
                )
                .on_hover_text("Verbindung trennen (als Host stoppt dabei den Server)")
                .clicked()
            {
                self.chat_disconnect();
            }
        });
    }

    /// Eine Zeile in der Sidebar (Kanal oder DM) mit Icon und Unread-Zähler.
    fn render_chat_conversation_row(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        target: ChatTarget,
        label: &str,
        icon: UiIcon,
    ) {
        let active = self.chat_state.active == Some(target);
        let unread = self
            .chat_state
            .unread
            .get(&target.key())
            .copied()
            .unwrap_or(0);

        let width = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
        let fill = if active {
            p.accent_soft
        } else if resp.hovered() {
            p.bg_hover
        } else {
            Color32::TRANSPARENT
        };
        let stroke = if active {
            Stroke::new(1.0_f32, p.accent_border)
        } else {
            Stroke::NONE
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(7),
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );

        // Icon links, Text dahinter, Unread-Zähler fett.
        let icon_rect =
            Rect::from_center_size(rect.left_center() + Vec2::new(16.0, 0.0), Vec2::splat(13.0));
        paint_ui_icon(
            ui.painter(),
            icon_rect,
            icon,
            Some(if active { p.accent_text } else { p.text_muted }),
        );

        let text = if unread > 0 {
            format!("{label}  ({unread})")
        } else {
            label.to_owned()
        };
        let text_color = if active {
            p.accent_text
        } else if unread > 0 {
            p.text_primary
        } else {
            p.text_muted
        };
        ui.painter().text(
            rect.left_center() + Vec2::new(30.0, 0.0),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(12.5),
            text_color,
        );
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.to_owned())
        });
        if resp.clicked() {
            self.chat_select(target);
        }
    }

    /// Rechte Seite: Nachrichtenverlauf und Eingabezeile.
    fn render_chat_conversation(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        let Some(active) = self.chat_state.active else {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("Wähle links einen Kanal oder eine Person aus.")
                        .color(p.text_muted),
                );
            });
            return;
        };
        let title = self.chat_state.target_name(&active);
        let is_channel = matches!(active, ChatTarget::Channel(_));

        // Kopfzeile.
        Frame::new()
            .fill(p.bg_sidebar)
            .stroke(Stroke::new(1.0_f32, p.border_subtle))
            .inner_margin(Margin::symmetric(14, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    draw_ui_icon(
                        ui,
                        16.0,
                        if is_channel {
                            UiIcon::Hash
                        } else {
                            UiIcon::User
                        },
                        Some(p.text_muted),
                    );
                    ui.label(
                        RichText::new(&title)
                            .size(15.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let count = self.chat_state.messages.len();
                        ui.label(
                            RichText::new(format!("{count} Nachrichten"))
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    });
                });
            });

        // Nachrichtenliste.
        ScrollArea::vertical()
            // In der Hoehe auf den Inhalt schrumpfen, damit die Eingabezeile
            // darunter sichtbar bleibt; bei langen Verlaeufen wird der
            // verfuegbare Platz gedeckelt.
            .auto_shrink([false, true])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.add_space(8.0);
                if self.chat_state.messages.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(24.0);
                        ui.label(
                            RichText::new("Noch keine Nachrichten.")
                                .size(13.0)
                                .color(p.text_muted),
                        );
                        ui.label(
                            RichText::new(
                                "Schreib die erste Nachricht — Emojis und Anhänge inklusive.",
                            )
                            .size(12.0)
                            .color(p.text_muted),
                        );
                    });
                }
                let me = self.chat_state.user_id;
                let messages = self.chat_state.messages.clone();
                for msg in &messages {
                    self.render_chat_message(ui, p, msg, me);
                }
                ui.add_space(8.0);
            });

        // Eingabezeile.
        Frame::new()
            .fill(p.bg_sidebar)
            .stroke(Stroke::new(1.0_f32, p.border_subtle))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                // Anhang-Chip vorab auslesen, um Borrow-Konflikte zu vermeiden.
                let pending = self
                    .chat_state
                    .pending_attachment
                    .as_ref()
                    .map(|a| (a.name.clone(), a.data.len()));
                if let Some((name, len)) = pending {
                    ui.horizontal(|ui| {
                        draw_ui_icon(ui, 14.0, UiIcon::Paperclip, Some(p.accent));
                        let kb = (len / 1024).max(1);
                        ui.label(
                            RichText::new(format!("{} ({} KB)", name, kb))
                                .size(12.0)
                                .color(p.text_muted),
                        );
                        if icon_only_button(
                            ui,
                            p,
                            UiIcon::Clear,
                            12.0,
                            Vec2::splat(20.0),
                            Some(p.text_muted),
                            p.bg_hover,
                            "Anhang entfernen",
                        )
                        .clicked()
                        {
                            self.chat_state.pending_attachment = None;
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if icon_only_button(
                        ui,
                        p,
                        UiIcon::Paperclip,
                        16.0,
                        Vec2::splat(30.0),
                        Some(p.text_muted),
                        p.bg_hover,
                        "Datei anhängen (max. ca. 6 MB)",
                    )
                    .clicked()
                    {
                        self.chat_pick_attachment();
                    }
                    if icon_only_button(
                        ui,
                        p,
                        UiIcon::Smile,
                        16.0,
                        Vec2::splat(30.0),
                        Some(p.text_muted),
                        p.bg_hover,
                        "Emoji einfügen",
                    )
                    .clicked()
                    {
                        self.chat_state.emoji_open = !self.chat_state.emoji_open;
                    }
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.chat_state.input)
                            .desired_width(ui.available_width() - 36.0)
                            .hint_text("Nachricht schreiben... (Enter senden)"),
                    );
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        self.chat_send_current();
                    }
                    if icon_only_button(
                        ui,
                        p,
                        UiIcon::Send,
                        15.0,
                        Vec2::splat(30.0),
                        Some(p.accent),
                        p.bg_hover,
                        "Nachricht senden",
                    )
                    .clicked()
                    {
                        self.chat_send_current();
                    }
                });
            });
    }

    /// Eine Nachrichtenblase (eigen rechts, fremd links, mit Anhang-Chip).
    fn render_chat_message(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        msg: &ChatMessage,
        me: i64,
    ) {
        let own = msg.sender_id == me;
        let sender = self.chat_state.display_of(msg.sender_id);
        let time = msg.created_at.get(11..16).unwrap_or("").to_owned();
        let msg = msg.clone();

        if own {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                self.chat_message_bubble(ui, p, &msg, true, &sender, &time);
            });
        } else {
            self.chat_message_bubble(ui, p, &msg, false, &sender, &time);
        }
        ui.add_space(2.0);
    }

    /// Zeichnet die eigentliche Blase einer Nachricht.
    fn chat_message_bubble(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        msg: &ChatMessage,
        own: bool,
        sender: &str,
        time: &str,
    ) {
        let fill = if own { p.accent_soft } else { p.bg_card };
        let stroke = if own {
            Stroke::new(1.0_f32, p.accent_border)
        } else {
            Stroke::new(1.0_f32, p.border_subtle)
        };
        Frame::new()
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_max_width((ui.available_width() * 0.7).max(260.0));
                if !own {
                    ui.label(
                        RichText::new(sender)
                            .size(11.5)
                            .strong()
                            .color(p.accent_text),
                    );
                }
                if !msg.body.is_empty() {
                    let mut body_text = RichText::new(&msg.body).size(13.5).color(p.text_primary);
                    if own {
                        body_text = body_text.weak();
                    }
                    ui.label(body_text);
                }
                if let Some(att) = &msg.attachment {
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        draw_ui_icon(ui, 14.0, UiIcon::Document, Some(p.text_muted));
                        // Anhänge, die in der History nur als Metadaten
                        // ankamen (Byte-Budget der History-Zeile), haben
                        // keine Daten und können nicht gespeichert werden.
                        let loaded = !att.data_b64.is_empty();
                        let label = if loaded {
                            let kb = (att.size_bytes() / 1024).max(1);
                            format!("{} ({} KB)", att.name, kb)
                        } else {
                            format!("{} (nicht geladen)", att.name)
                        };
                        ui.label(RichText::new(label).size(12.0).color(p.text_muted));
                        if loaded {
                            let msg = msg.clone();
                            if ui
                                .link(RichText::new("Speichern").size(11.5))
                                .on_hover_text("Anhang unter beliebigem Pfad speichern")
                                .clicked()
                            {
                                self.chat_save_attachment(&msg);
                            }
                        }
                    });
                }
                ui.label(RichText::new(time).size(10.5).color(p.text_muted).weak());
            });
    }

    /// Emoji-Picker als schwebendes Fenster über der Eingabezeile.
    fn render_chat_emoji_picker(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.chat_state.emoji_open || self.chat_state.mode != ChatMode::Connected {
            return;
        }
        let mut insert: Option<String> = None;
        egui::Window::new("Emoji")
            .id(egui::Id::new("chat_emoji_picker"))
            .anchor(egui::Align2::LEFT_BOTTOM, [70.0, -110.0])
            .resizable(false)
            .collapsible(false)
            .frame(
                Frame::new()
                    .fill(p.bg_card)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .shadow(egui::epaint::Shadow::NONE),
            )
            .show(ctx, |ui| {
                // Kategorie-Tabs.
                ui.horizontal(|ui| {
                    for (idx, cat) in EMOJI_CATEGORIES.iter().enumerate() {
                        let active = self.chat_state.emoji_category == idx;
                        let btn = ui
                            .add(
                                egui::Button::new(RichText::new(cat.tab).size(16.0))
                                    .fill(if active {
                                        p.accent_soft
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::splat(28.0)),
                            )
                            .on_hover_text(cat.name);
                        if btn.clicked() {
                            self.chat_state.emoji_category = idx;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_only_button(
                            ui,
                            p,
                            UiIcon::Clear,
                            13.0,
                            Vec2::splat(22.0),
                            Some(p.text_muted),
                            p.bg_hover,
                            "Picker schließen",
                        )
                        .clicked()
                        {
                            self.chat_state.emoji_open = false;
                        }
                    });
                });
                ui.separator();

                // Emoji-Raster.
                let emojis = EMOJI_CATEGORIES[self.chat_state.emoji_category].emojis;
                ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(3.0);
                        for emoji in emojis {
                            let btn = ui.add(
                                egui::Button::new(RichText::new(*emoji).size(19.0))
                                    .fill(Color32::TRANSPARENT)
                                    .corner_radius(CornerRadius::same(5))
                                    .min_size(Vec2::new(34.0, 30.0)),
                            );
                            if btn.clicked() {
                                insert = Some((*emoji).to_owned());
                            }
                        }
                    });
                });
            });
        if let Some(emoji) = insert {
            self.chat_state.input.push_str(&emoji);
            self.chat_state.emoji_open = false;
        }
    }
}
