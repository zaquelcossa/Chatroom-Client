
use std::env;
use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpStream;
use std::thread;

fn main() {
    // Get server address from command-line argument,
    // or use localhost by default.
    let address = env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:3500".to_string());

    println!("Connecting to {}...", address);

    let stream = match TcpStream::connect(&address) {
        Ok(stream) => stream,
        Err(error) => {
            eprintln!("Could not connect to server: {}", error);
            return;
        }
    };

    println!("Connected to Chatroom!");
    println!("Type /help to see available commands.");

    // Clone the connection so one thread can receive
    // messages while the main thread sends messages.
    let reader_stream = match stream.try_clone() {
        Ok(stream) => stream,
        Err(error) => {
            eprintln!("Could not create reader: {}", error);
            return;
        }
    };

    // Receiving thread
    thread::spawn(move || {
        let mut reader = BufReader::new(reader_stream);
        let mut message = String::new();

        loop {
            message.clear();

            match reader.read_line(&mut message) {
                Ok(0) => {
                    println!("\nDisconnected from server.");
                    break;
                }

                Ok(_) => {
                    print!("{}", message);
                    let _ = io::stdout().flush();
                }

                Err(error) => {
                    eprintln!("\nError receiving message: {}", error);
                    break;
                }
            }
        }
    });

    // Sending loop
    let mut writer = stream;
    let stdin = io::stdin();

    loop {
        print!("> ");
        let _ = io::stdout().flush();

        let mut input = String::new();

        if stdin.read_line(&mut input).is_err() {
            println!("Error reading input.");
            break;
        }

        // Remove only the line ending.
        let command = input
            .trim_end_matches('\n')
            .trim_end_matches('\r');

        if command.is_empty() {
            continue;
        }

        if command == "/help" {
            println!("Available commands:");
            println!("  /join username          Join the chatroom");
            println!("  /public message         Send a public message");
            println!("  /private user message   Send a private message");
            println!("  /exit                   Exit the chatroom");
            println!("  /help                   Show available commands");
            continue;
        }

        let protocol_message = if let Some(username) = command.strip_prefix("/join ") {
            format!("JOIN {}", username)
        } else if command == "/join" {
            "JOIN".to_string()
        } else if let Some(message) = command.strip_prefix("/public ") {
            format!("PUBLIC {}", message)
        } else if command == "/public" {
            "PUBLIC".to_string()
        } else if let Some(arguments) = command.strip_prefix("/private ") {
            match arguments.split_once(' ') {
                Some((recipient, message)) => {
                    format!("PRIVATE {} {}", recipient, message)
                }
                None => {
                    format!("PRIVATE {}", arguments)
                }
            }
        } else if command == "/private" {
            "PRIVATE".to_string()
        } else if command == "/exit" {
            "EXIT".to_string()
        } else {
            println!("Unknown command. Type /help for help.");
            continue;
        };

        // Send the protocol command using CRLF.
        let outgoing = format!("{}\r\n", protocol_message);

        if let Err(error) = writer.write_all(outgoing.as_bytes()) {
            eprintln!("Error sending message: {}", error);
            break;
        }

        if let Err(error) = writer.flush() {
            eprintln!("Error flushing connection: {}", error);
            break;
        }

        if command == "/exit" {
            println!("Exiting chatroom...");
            break;
        }
    }
}
