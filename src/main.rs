//! hyprpicker — SigmaOS color picker utilities.
//!
//! The interactive picker needs a Wayland layer surface; this CLI covers
//! the color math and conversion side:
//!
//!   hyprpicker parse <color>           Show all representations
//!   hyprpicker convert <color> <fmt>   Convert to hex/rgb/hsl/hsv/hypr
//!   hyprpicker contrast <c1> <c2>      WCAG contrast ratio
//!   hyprpicker luminance <color>       Relative luminance
//!   hyprpicker copy <color>            Copy #RRGGBB to clipboard
//!                                      (wl-copy/xclip/xsel if present)
//!
//! Formats: #RGB #RRGGBB #RRGGBBAA, rgb()/rgba(), hsl()/hsla(),
//! hsv()/hsva(), 0xRRGGBB, 0xAARRGGBB.

use sigmaos_hyprpicker::color::{Color, ColorError};
use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

fn usage() -> ! {
    eprintln!("usage: hyprpicker parse|convert|contrast|luminance|copy <args>");
    std::process::exit(2);
}

fn emit(s: &str) -> ExitCode {
    let mut out = std::io::stdout().lock();
    match out.write_all(s.as_bytes()).and_then(|_| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hyprpicker: write failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn parse_or_fail(s: &str) -> Result<Color, ExitCode> {
    Color::parse(s).map_err(|e: ColorError| {
        eprintln!("hyprpicker: {e}");
        ExitCode::FAILURE
    })
}

fn describe(c: &Color) -> String {
    format!(
        "input components: r={} g={} b={} a={}\nhex:        {}\nhyprland:   {}\nrgb:        {}\nhsl:        {}\nhsv:        {}\nluminance:  {:.4}\n",
        c.r,
        c.g,
        c.b,
        c.a,
        c.to_hex(),
        c.to_hypr_hex(),
        c.to_rgb_string(),
        c.to_hsl_string(),
        c.to_hsv_string(),
        c.luminance()
    )
}

fn convert(c: &Color, fmt: &str) -> Result<String, ColorError> {
    match fmt.to_ascii_lowercase().as_str() {
        "hex" => Ok(c.to_hex()),
        "hypr" | "hyprland" | "0x" => Ok(c.to_hypr_hex()),
        "rgb" => Ok(c.to_rgb_string()),
        "hsl" => Ok(c.to_hsl_string()),
        "hsv" => Ok(c.to_hsv_string()),
        other => Err(ColorError::BadFormat(format!(
            "unknown output format '{other}'"
        ))),
    }
}

/// Copy text to the system clipboard via the first available tool.
fn copy_clipboard(text: &str) -> Result<(), String> {
    for tool in ["wl-copy", "xclip", "xsel"] {
        let mut cmd = match tool {
            "wl-copy" => {
                let mut c = Command::new(tool);
                c.stdin(Stdio::piped());
                c
            }
            "xclip" => {
                let mut c = Command::new(tool);
                c.arg("-selection").arg("clipboard");
                c.stdin(Stdio::piped());
                c
            }
            _ => {
                let mut c = Command::new(tool);
                c.arg("--clipboard").arg("--input");
                c.stdin(Stdio::piped());
                c
            }
        };
        match cmd.spawn() {
            Ok(mut child) => {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                // xclip/xsel may stay resident owning the selection — don't
                // wait for exit; wl-copy exits after stdin closes.
                if tool == "wl-copy" {
                    let status = child.wait().map_err(|e| e.to_string())?;
                    if status.success() {
                        return Ok(());
                    }
                } else {
                    // give it a moment then assume success if still running
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    return Ok(());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{tool}: {e}")),
        }
    }
    Err("no clipboard tool found (wl-copy/xclip/xsel)".into())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { usage() };

    match cmd.as_str() {
        "parse" => {
            let Some(s) = args.get(1) else { usage() };
            match parse_or_fail(s) {
                Ok(c) => emit(&describe(&c)),
                Err(e) => e,
            }
        }
        "convert" => {
            let (Some(s), Some(fmt)) = (args.get(1), args.get(2)) else {
                usage()
            };
            match parse_or_fail(s).and_then(|c| {
                convert(&c, fmt).map_err(|e| {
                    eprintln!("hyprpicker: {e}");
                    ExitCode::FAILURE
                })
            }) {
                Ok(out) => emit(&format!("{out}\n")),
                Err(e) => e,
            }
        }
        "contrast" => {
            let (Some(a), Some(b)) = (args.get(1), args.get(2)) else {
                usage()
            };
            match (parse_or_fail(a), parse_or_fail(b)) {
                (Ok(c1), Ok(c2)) => emit(&format!("{:.2}:1\n", c1.contrast(&c2))),
                (Err(e), _) | (_, Err(e)) => e,
            }
        }
        "luminance" => {
            let Some(s) = args.get(1) else { usage() };
            match parse_or_fail(s) {
                Ok(c) => emit(&format!("{:.4}\n", c.luminance())),
                Err(e) => e,
            }
        }
        "copy" => {
            let Some(s) = args.get(1) else { usage() };
            match parse_or_fail(s) {
                Ok(c) => match copy_clipboard(&c.to_hex()) {
                    Ok(()) => {
                        println!("copied {}", c.to_hex());
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("hyprpicker: {e}");
                        ExitCode::FAILURE
                    }
                },
                Err(e) => e,
            }
        }
        _ => usage(),
    }
}
