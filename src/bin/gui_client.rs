
use eframe::egui;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::sync::Arc;

struct ChatClient {
    server_address: String,
    username: String,
    recipient: String,
    message_input: String,
    private_message_input: String,

    connected: bool,
    joined: bool,
    status: String,

    writer: Option<TcpStream>,
    incoming: Option<Receiver<String>>,

    messages: Vec<String>,
    users: Vec<String>,
}

impl Default for ChatClient {
    fn default() -> Self {
        Self {
            server_address: "127.0.0.1:3500".to_string(),
            username: String::new(),
            recipient: String::new(),
            message_input: String::new(),
            private_message_input: String::new(),

            connected: false,
            joined: false,
            status: "Not connected".to_string(),

            writer: None,
            incoming: None,

            messages: Vec::new(),
            users: Vec::new(),
        }
    }
}

impl ChatClient {
    fn connect(&mut self) {
        match TcpStream::connect(&self.server_address) {
            Ok(stream) => {
                let reader_stream = match stream.try_clone() {
                    Ok(s) => s,
                    Err(e) => {
                        self.status = format!("Connection error: {}", e);
                        return;
                    }
                };

                let (tx, rx) = mpsc::channel();

                // Receive server messages on a separate thread.
                thread::spawn(move || {
                    let reader = BufReader::new(reader_stream);

                    for line in reader.lines() {
                        match line {
                            Ok(message) => {
                                if tx.send(message).is_err() {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }

                    let _ = tx.send("DISCONNECTED".to_string());
                });

                self.writer = Some(stream);
                self.incoming = Some(rx);
                self.connected = true;
                self.status = "Connected to server".to_string();
                self.messages.clear();
                self.users.clear();
            }

            Err(e) => {
                self.status = format!("Could not connect: {}", e);
            }
        }
    }

    fn send_protocol(&mut self, command: &str) {
        if let Some(writer) = &mut self.writer {
            let outgoing = format!("{}\r\n", command);

            if let Err(e) = writer.write_all(outgoing.as_bytes()) {
                self.status = format!("Send error: {}", e);
            }
        }
    }

    fn process_messages(&mut self) {
        let mut received = Vec::new();

        if let Some(rx) = &self.incoming {
            while let Ok(message) = rx.try_recv() {
                received.push(message);
            }
        }

        for message in received {
            if message == "DISCONNECTED" {
                self.connected = false;
                self.joined = false;
                self.writer = None;
                self.status = "Disconnected from server".to_string();
                continue;
            }

            // Successful JOIN
            if message == "100" {
                self.joined = true;
                self.status = "Successfully joined the chatroom".to_string();
            }

            // Successful EXIT
            else if message == "200" {
                self.joined = false;
                self.connected = false;
                self.writer = None;
                self.status = "You have exited the chatroom".to_string();
            }

            // JOINED notification
            else if let Some(username) = message.strip_prefix("JOINED ") {
                if !self.users.iter().any(|u| u == username) {
                    self.users.push(username.to_string());
                }

                self.messages.push(format!("{} joined the chat", username));
            }

            // LEFT notification
            else if let Some(username) = message.strip_prefix("LEFT ") {
                self.users.retain(|u| u != username);
                self.messages.push(format!("{} left the chat", username));
            }

            // Public message
            else if let Some(content) = message.strip_prefix("PUBLIC ") {
                if let Some((username, text)) = content.split_once(' ') {
                    self.messages.push(format!("{}: {}", username, text));
                }
            }

            // Private message
            else if let Some(content) = message.strip_prefix("PRIVATE ") {
                if let Some((username, text)) = content.split_once(' ') {
                    self.messages.push(format!("Private {}: {}", username, text));
                }
            }

            // Other server responses
            // Other server responses
else {
    self.status = match message.as_str() {
        "101" => "Error: Username is already taken".to_string(),
        "102" => "Error: Username cannot exceed 16 characters".to_string(),
        "103" => "Error: Username contains invalid characters".to_string(),
        "104" => "Error: Username cannot be empty".to_string(),

        "200" => "Successfully exited the chatroom".to_string(),

        "300" => "Public message sent successfully".to_string(),
        "301" => "Error: Public message exceeds 1000 characters".to_string(),

        "400" => "Private message sent successfully".to_string(),
        "401" => "Error: Recipient does not exist".to_string(),
        "402" => "Error: Private message exceeds 1000 characters".to_string(),
        "403" => "Error: Invalid private message recipient".to_string(),

        "500" => "Error: Invalid command or message format".to_string(),

        _ => format!("Server response: {}", message),
    };
}
        }
    }

    fn send_public(&mut self) {
        let message = self.message_input.clone();

        if message.trim().is_empty() {
            return;
        }

        self.send_protocol(&format!("PUBLIC {}", message));
        self.message_input.clear();
    }

    fn send_private(&mut self) {
    let message = self.private_message_input.clone();
    let recipient = self.recipient.trim().to_string();

    if recipient.is_empty() || message.trim().is_empty() {
        return;
    }

    self.send_protocol(&format!("PRIVATE {} {}", recipient, message));
    self.private_message_input.clear();
}
}

impl eframe::App for ChatClient {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_messages();

        // Refresh so incoming messages appear automatically.
        ctx.request_repaint_after(std::time::Duration::from_millis(100));

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Rust Chatroom");

                ui.separator();

                if self.connected {
                    ui.colored_label(
                        egui::Color32::LIGHT_GREEN,
                        "Connected",
                    );
                } else {
                    ui.colored_label(
                        egui::Color32::LIGHT_RED,
                        "Disconnected",
                    );
                }

                ui.separator();

                ui.label(&self.status);
            });
        });

        // Connection screen
        if !self.connected {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(100.0);

                    ui.heading("Welcome to Chatroom");

                    ui.add_space(25.0);

                    ui.label("Server address");

                    ui.add(
                        egui::TextEdit::singleline(&mut self.server_address)
                            .desired_width(300.0),
                    );

                    ui.add_space(15.0);

                    if ui.button("Connect").clicked() {
                        self.connect();
                    }

                    ui.add_space(20.0);

                    ui.label("Default server: 127.0.0.1:3500");
                });
            });

            return;
        }

        // Username / join screen
        if !self.joined {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(100.0);

                    ui.heading("Join the Chatroom");

                    ui.add_space(20.0);

                    ui.label("Choose a username");

                    ui.add(
                        egui::TextEdit::singleline(&mut self.username)
                            .desired_width(250.0),
                    );

                    ui.add_space(15.0);

                    if ui.button("Join Chatroom").clicked() {
                        self.send_protocol(&format!("JOIN {}", self.username));
                    }

                    ui.add_space(20.0);

                    if ui.button("Disconnect").clicked() {
                        self.writer = None;
                        self.connected = false;
                        self.incoming = None;
                        self.status = "Disconnected".to_string();
                    }
                });
            });

            return;
        }

        // Connected chat interface
        egui::SidePanel::left("users")
            .default_width(190.0)
            .show(ctx, |ui| {
                ui.heading("Chatroom");
                ui.separator();

                ui.label("Connected users");

                ui.add_space(10.0);

                for user in &self.users {
                    ui.label(format!("● {}", user));
                }

                ui.add_space(20.0);

                let exit_button = egui::Button::new(
                    egui::RichText::new("Exit Chatroom")
                        .size(17.0)
                        .color(egui::Color32::WHITE)
                )
                .fill(egui::Color32::from_rgb(190, 45, 45))
                .min_size(egui::vec2(ui.available_width(), 42.0));

                if ui.add(exit_button).clicked() {
                    self.send_protocol("EXIT");
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Messages");
            ui.separator();

            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for message in &self.messages {
                        ui.label(
                            egui::RichText::new(message).size(18.0)
    );
}
                });

            ui.separator();

            ui.label("Send a public message");

            ui.horizontal(|ui| {
                let response = ui.add_sized(
                    [ui.available_width(), 40.0],
                    egui::TextEdit::singleline(&mut self.message_input)
                        .font(egui::FontId::proportional(18.0))
                        .hint_text("Type your message..."),
                );

                if ui.button("Send").clicked()
                    || (response.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.send_public();
                }
            });

            ui.add_space(15.0);

           ui.label("Send a private message");

ui.horizontal(|ui| {
    let available_width = ui.available_width();

    let username_width = 180.0;
    let button_width = 110.0;

    // Use the remaining space for the private message
    let message_width =
    (available_width - username_width - button_width - 55.0).max(100.0);

    ui.add_sized(
        [username_width, 42.0],
        egui::TextEdit::singleline(&mut self.recipient)
            .font(egui::FontId::proportional(18.0))
            .hint_text("Username"),
    );

    let response = ui.add_sized(
        [message_width, 42.0],
        egui::TextEdit::singleline(&mut self.private_message_input)
            .font(egui::FontId::proportional(18.0))
            .hint_text("Private message..."),
    );

    let send_button = egui::Button::new(
        egui::RichText::new("Send Private").size(17.0)
    )
    .min_size(egui::vec2(button_width, 42.0));

    if ui.add(send_button).clicked()
        || (response.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter)))
    {
        self.send_private();
    }
}); 
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 600.0])
            .with_min_inner_size([650.0, 450.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Rust Chatroom",
        options,
        Box::new(|cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let mut fonts = egui::FontDefinitions::default();

        if let Ok(font_bytes) =
            std::fs::read(r"C:\Windows\Fonts\seguiemj.ttf")
        {
            fonts.font_data.insert(
                "emoji".to_owned(),
                Arc::new(egui::FontData::from_owned(font_bytes)),
            );

            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "emoji".to_owned());

            cc.egui_ctx.set_fonts(fonts);
        }

        Ok(Box::new(ChatClient::default()))
    }),
    )
}