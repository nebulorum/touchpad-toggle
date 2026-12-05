use std::path::PathBuf;

use clap::{Parser, Subcommand};
use touchpad_toggle_lib::{TPadResult, Touchpad, TouchpadConfig, TouchpadState};

#[derive(Debug, Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    /// hidraw device node to use instead of udev auto-discovery
    #[arg(long, value_name = "PATH", global = true)]
    device: Option<PathBuf>,

    /// feature report id to use instead of HID descriptor auto-detection
    #[arg(long, value_name = "N", global = true)]
    report_id: Option<u8>,

    #[command(subcommand)]
    action: Action,
}

#[derive(Copy, Clone, Debug, Subcommand)]
enum Action {
    /// Turn the touchpad on
    On,
    /// Turn the touchpad off
    Off,
    /// Switch between on and off
    Toggle,
    /// Print the current touchpad state and detection results
    Status,
}

fn describe(state: TouchpadState) -> &'static str {
    match state {
        TouchpadState::Disabled => "off",
        TouchpadState::ButtonsEnabled => "partially on (buttons only)",
        TouchpadState::SurfaceEnabled => "partially on (surface only)",
        TouchpadState::Enabled => "on",
    }
}

fn run() -> TPadResult<()> {
    let cli = Cli::parse();

    let config = TouchpadConfig {
        device_path: cli.device,
        report_id: cli.report_id,
    };
    let mut tpad = Touchpad::with_config(config)?;

    match cli.action {
        Action::Status => {
            println!("state: {}", describe(tpad.touchpad_state()?));
            println!("device: {}", tpad.path().display());
            println!("report id: {}", tpad.report_id());
        }
        action => {
            let state = match action {
                Action::On => TouchpadState::Enabled,
                Action::Off => TouchpadState::Disabled,
                Action::Toggle => {
                    if tpad.touchpad_state()?.is_enabled() {
                        TouchpadState::Disabled
                    } else {
                        TouchpadState::Enabled
                    }
                }
                Action::Status => unreachable!("handled above"),
            };

            tpad.set_touchpad_state(state)?;
            println!("touchpad {}", describe(state));
        }
    }

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
