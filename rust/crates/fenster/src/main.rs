//! `werkbank-fenster`: the app window of the pilot.
//!
//! ```text
//! werkbank-fenster                            the window on the service over the local path (DI-L11), with the start file
//!                                             of the service at /etc/werkbank/kern.json (Linux, macOS; none under Windows)
//! werkbank-fenster --startdatei <datei>       the same with another start file of the service
//! werkbank-fenster --attrappe ziel|heute     the window on the mock-up of the local path (target state or today's messages)
//! werkbank-fenster --attrappe ziel --admin   the same, the viewer an admin of the mock-up (B78)
//! werkbank-fenster --attrappe ziel --szene <name> --thema hell|dunkel
//!                                             the window on one situation of OF13 (the names of --bilder), for the
//!                                             acceptance pictures of a real start
//! werkbank-fenster --bilder <ordner>          the pictures of OF13 without a window (1280 px, light and dark)
//! werkbank-fenster --licenses                 the notice of the files taken into the crate (the bold font)
//! ```
//! Without `--attrappe` the window connects over the local path (`fenster::lokal`) before it opens. When that fails, no frame
//! goes out: one line `werkbank-fenster: <sentence> (Code <code>)` and an exit code of its own (contract `seite`, addendum
//! "Client des App-Fensters (DI-L11)").
//!
//! Exit codes: 0 the window closed or the call is done; 5 under Windows the search for libraries cannot be narrowed to System32
//! (`dllsuche`, the first step of `main`); 1 the pictures were not written, `--licenses` failed, or the window ended
//! with another error of eframe; 2 a wrong call, or a start file of the service that is missing, invalid or without `lokal`;
//! 75 no service listens on the local path (`EX_TEMPFAIL`); 77 a check of the local path refused: the server is not the own
//! account or cannot be checked, the folder or the channel is wrong, or the own identity cannot be measured (`EX_NOPERM`); 69 the system offers no usable OpenGL 2.0 for
//! the window (`EX_UNAVAILABLE` of sysexits; the workbench uses 69 for a missing part, fail closed): the window says so in one
//! line with the way out, and a second line names the error of eframe; 78 under Windows the variable `GLUTIN_WGL_OPENGL_DLL` is
//! set (`EX_CONFIG` of sysexits), the second step of `main`: glutin would load the OpenGL library named there instead of
//! `opengl32.dll` of System32, with a path from any folder.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fenster::attrappe::{Attrappe, Form};
use fenster::fenster::{Fenster, Szene};
use fenster::lokal::{self, Wecker};
use fenster::merken::{self, Merken};
use fenster::weg::Weg;

/// The exit code when the system offers no usable OpenGL 2.0 (`EX_UNAVAILABLE` of sysexits).
const OHNE_OPENGL: u8 = 69;

/// The line of the window without OpenGL, ASCII like the other lines on stderr.
const MELDUNG_OHNE_OPENGL: &str = "werkbank-fenster: Dieses System bietet kein nutzbares OpenGL 2.0. Darum startet das Fenster nicht. Abhilfe: einen Grafiktreiber mit OpenGL 2.0 installieren.";

/// The exit code when the environment names another OpenGL library for glutin (`EX_CONFIG` of sysexits).
#[cfg(any(windows, test))]
const UMGEBUNG_OPENGL: u8 = 78;

/// The variable of glutin 0.32 (`src/api/wgl/display.rs`) that replaces the name `opengl32.dll` for its `LoadLibraryW`.
#[cfg(any(windows, test))]
const GLUTIN_OPENGL_VARIABLE: &str = "GLUTIN_WGL_OPENGL_DLL";

/// The line of the window when that variable is set, ASCII like the other lines on stderr.
#[cfg(any(windows, test))]
const MELDUNG_UMGEBUNG_OPENGL: &str = "werkbank-fenster: Die Umgebungsvariable GLUTIN_WGL_OPENGL_DLL ist gesetzt. Sie wuerde die OpenGL-Bibliothek des Fensters ersetzen. Darum startet das Fenster nicht. Abhilfe: die Variable entfernen.";

const HILFE: &str = "werkbank-fenster [--startdatei <datei>] | --attrappe ziel|heute [--admin] | --attrappe ziel --szene <name> --thema hell|dunkel | --bilder <ordner> | --licenses\n";

/// A situation of OF13 for a real start: the situation, whether the viewer is an admin, the theme of the system.
struct Lage {
    szene: Szene,
    admin: bool,
    dunkel: bool,
}

fn melden(text: &str) {
    let _ = writeln!(std::io::stderr(), "{text}");
}

fn main() -> ExitCode {
    // Windows: libraries named without a path come from System32 only (exit code 5 when that cannot be set). The flag of the
    // linker covers the static imports only; opengl32 loads the driver of the graphics card at run time.
    #[cfg(windows)]
    if let Some(code) = dllsuche::haerten("werkbank-fenster") {
        return ExitCode::from(code);
    }
    // Windows: glutin takes the name of the OpenGL library from the environment when the variable is set; the hardened search
    // does not help against a path, so the window does not start then (the variable is read, never removed)
    #[cfg(windows)]
    if let Some((code, zeile)) =
        umgebung_pruefen(std::env::var_os(GLUTIN_OPENGL_VARIABLE).is_some())
    {
        return beenden(code, &[zeile.to_owned()]);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["--bilder", ordner] => match fenster::bilder(&PathBuf::from(ordner)) {
            Ok(dateien) => {
                for d in dateien {
                    let _ = writeln!(std::io::stdout(), "{}", d.display());
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                melden(&format!("werkbank-fenster: Bilder nicht geschrieben: {e}"));
                ExitCode::from(1)
            }
        },
        ["--attrappe", form] | ["--attrappe", form, "--admin"] => {
            let form = match *form {
                "ziel" => Form::Ziel,
                "heute" => Form::Heute,
                _ => {
                    melden(HILFE);
                    return ExitCode::from(2);
                }
            };
            fenster_zeigen(form, args.len() == 3, None)
        }
        ["--attrappe", "ziel", "--szene", name, "--thema", thema] => {
            let Some((_, szene, admin)) = fenster::szenen().into_iter().find(|(n, _, _)| n == name)
            else {
                melden(HILFE);
                return ExitCode::from(2);
            };
            let dunkel = match *thema {
                "hell" => false,
                "dunkel" => true,
                _ => {
                    melden(HILFE);
                    return ExitCode::from(2);
                }
            };
            fenster_zeigen(
                Form::Ziel,
                admin,
                Some(Lage {
                    szene,
                    admin,
                    dunkel,
                }),
            )
        }
        ["--licenses"] => {
            if std::io::stdout()
                .write_all(fenster::NOTICE.as_bytes())
                .is_ok()
            {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        ["--hilfe" | "-h"] => {
            let _ = write!(std::io::stdout(), "{HILFE}");
            ExitCode::SUCCESS
        }
        [] => lokal_zeigen(None),
        ["--startdatei", datei] => lokal_zeigen(Some(Path::new(datei))),
        _ => {
            melden(HILFE);
            ExitCode::from(2)
        }
    }
}

/// The window that takes the situation after the first frames, as `--bilder` does.
struct Szenenstart {
    f: Fenster,
    lage: Option<Lage>,
    bilder: usize,
}

impl eframe::App for Szenenstart {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.bilder += 1;
        // first frames take the stream and subscribe, then the situation; the window paints on until it stands still
        if self.bilder == 4
            && let Some(lage) = self.lage.take()
        {
            self.f.szene(&lage.szene);
        }
        eframe::App::ui(&mut self.f, ui, frame);
        if self.bilder < 30 {
            ui.ctx().request_repaint();
        }
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        eframe::App::on_exit(&mut self.f, gl);
    }
}

/// The window on the service: first the local path with both checks (DI-L11 point 3), then the window. A refusal ends before
/// the window with its line and its exit code; no frame went out.
fn lokal_zeigen(startdatei: Option<&Path>) -> ExitCode {
    let weg = match lokal::oeffnen(startdatei) {
        Ok(w) => w,
        Err(a) => return beenden(a.exit(), &[a.zeile()]),
    };
    let wecker = weg.wecker();
    fenster_laufen(Box::new(weg), Some(wecker), None)
}

fn fenster_zeigen(form: Form, admin: bool, lage: Option<Lage>) -> ExitCode {
    let (attrappe, griff) = Attrappe::neu(form);
    // a situation sets the viewer as the situation does; otherwise `--admin` does (B78)
    griff
        .borrow_mut()
        .admin_setzen(lage.as_ref().map_or(admin, |l| l.admin));
    fenster_laufen(Box::new(attrappe), None, lage)
}

/// The window on the path `weg`; `wecker` gets the context of egui, so that the thread of a real path can wake the window.
fn fenster_laufen(weg: Box<dyn Weg>, wecker: Option<Wecker>, lage: Option<Lage>) -> ExitCode {
    let datei = merken::datei();
    let gemerkt = datei.as_deref().map(Merken::lesen).unwrap_or_default();
    let (b, h) = gemerkt.groesse.unwrap_or((1280.0, 800.0));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Werkbank")
        .with_inner_size([b, h])
        .with_min_inner_size([720.0, 480.0]);
    if let Some((x, y)) = gemerkt.lage {
        viewport = viewport.with_position([x, y]);
    }
    let optionen = eframe::NativeOptions {
        viewport,
        // Control+C goes to the program as a key (SE1 point 6); the window copies with Control+Shift+C itself
        clipboard_shortcuts: false,
        ..eframe::NativeOptions::default()
    };
    let ergebnis = eframe::run_native(
        "Werkbank",
        optionen,
        Box::new(move |cc| {
            fenster::einrichten(&cc.egui_ctx);
            if let Some(w) = &wecker {
                w.setzen(cc.egui_ctx.clone());
            }
            // OF4 point 1: the font of the system in front of the fixed fonts; without it the fixed fonts stay, with one line
            let (system, zeilen) = fenster::systemschrift::laden();
            for z in &zeilen {
                melden(z);
            }
            if system.is_some() {
                cc.egui_ctx
                    .set_fonts(fenster::systemschrift::schriften_mit(system.as_ref()));
            }
            let mut f = Fenster::neu(weg, gemerkt, datei);
            // OF14 point 10: the text size of the system, read again when the window gets the focus back
            f.textgroesse = fenster::systemschrift::textgroesse;
            // B75 under macOS: the menu bar of the system, now that the application exists
            #[cfg(target_os = "macos")]
            f.menueleiste_einrichten(&cc.egui_ctx);
            let Some(l) = lage else {
                return Ok(Box::new(f));
            };
            f.system_dunkel = Some(l.dunkel);
            Ok(Box::new(Szenenstart {
                f,
                lage: Some(l),
                bilder: 0,
            }))
        }),
    );
    let (code, zeilen) = ende(ergebnis);
    beenden(code, &zeilen)
}

/// Writes the lines on stderr and ends with the code. Under Windows the first line also goes to a message window when its
/// console closes with the process (started from Explorer); stderr is written first, and a failed window changes nothing.
fn beenden(code: u8, zeilen: &[String]) -> ExitCode {
    for z in zeilen {
        melden(z);
    }
    #[cfg(windows)]
    if let Some(erste) = zeilen.first() {
        use std::io::IsTerminal as _;
        if meldungsfenster(
            code,
            std::io::stderr().is_terminal(),
            winsys::konsole_prozesse(),
        ) {
            let _ = winsys::meldungsfenster("werkbank-fenster", erste);
        }
    }
    ExitCode::from(code)
}

/// The second step under Windows: when the variable of glutin is set (`gesetzt`, whatever its value, also empty), the window
/// does not start, with code 78 and its line; otherwise `None`.
#[cfg(any(windows, test))]
fn umgebung_pruefen(gesetzt: bool) -> Option<(u8, &'static str)> {
    gesetzt.then_some((UMGEBUNG_OPENGL, MELDUNG_UMGEBUNG_OPENGL))
}

/// Whether an error of eframe says that the system offers no usable OpenGL: the errors of glutin (no configuration, no context,
/// no current context) and of the painter of `egui_glow` (below OpenGL 2.0, a shader that does not compile).
fn ohne_opengl(e: &eframe::Error) -> bool {
    matches!(
        e,
        eframe::Error::Glutin(_) | eframe::Error::NoGlutinConfigs(..) | eframe::Error::OpenGL(_)
    )
}

/// Whether the window shows the line of exit code 69, 75, 77 or 78 also in a message window under Windows. Only when all hold:
/// the code is 69, 75, 77 or 78 (75 and 77: the local path, DI-L11), stderr is a console (`stderr_konsole`, `is_terminal`), and that console belongs to this process alone (`prozesse` is 1,
/// from `GetConsoleProcessList`). Windows makes such a console for a console program started from Explorer or a shortcut, and
/// it closes with the process, so the line on stderr is gone unread. A console shared with a shell or a script (2 or more), an
/// unknown console (0), and stderr in a file or a pipe keep the line on stderr only: no window waits for a click and blocks a
/// script or a run that reads the redirected stderr.
#[cfg(any(windows, test))]
fn meldungsfenster(code: u8, stderr_konsole: bool, prozesse: u32) -> bool {
    matches!(
        code,
        OHNE_OPENGL | UMGEBUNG_OPENGL | lokal::EXIT_NICHT_ERREICHBAR | lokal::EXIT_ABGELEHNT
    ) && stderr_konsole
        && prozesse == 1
}

/// The exit code and the lines on stderr for the result of `eframe::run_native`.
fn ende(ergebnis: Result<(), eframe::Error>) -> (u8, Vec<String>) {
    match ergebnis {
        Ok(()) => (0, Vec::new()),
        Err(e) if ohne_opengl(&e) => (
            OHNE_OPENGL,
            vec![
                MELDUNG_OHNE_OPENGL.to_owned(),
                format!("werkbank-fenster: {e}"),
            ],
        ),
        Err(e) => (1, vec![format!("werkbank-fenster: {e}")]),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GLUTIN_OPENGL_VARIABLE, MELDUNG_OHNE_OPENGL, MELDUNG_UMGEBUNG_OPENGL, OHNE_OPENGL,
        UMGEBUNG_OPENGL, ende, meldungsfenster, umgebung_pruefen,
    };

    fn glutin_fehler() -> glutin::error::Error {
        glutin::error::ErrorKind::NotSupported("test: no context").into()
    }

    /// The three errors of eframe without OpenGL end with 69, the line with the way out first, then the error of eframe.
    #[test]
    fn ohne_opengl_endet_mit_69_und_der_meldung() {
        let faelle = [
            eframe::Error::OpenGL(eframe::egui_glow::PainterError::from(
                "egui_glow requires opengl 2.0+. ".to_owned(),
            )),
            eframe::Error::Glutin(glutin_fehler()),
            eframe::Error::NoGlutinConfigs(
                glutin::config::ConfigTemplateBuilder::new().build(),
                Box::new(glutin_fehler()),
            ),
        ];
        for fall in faelle {
            let text = fall.to_string();
            let (code, zeilen) = ende(Err(fall));
            assert_eq!(code, OHNE_OPENGL, "{text}");
            assert_eq!(code, 69);
            assert_eq!(zeilen.len(), 2, "{zeilen:?}");
            assert_eq!(zeilen[0], MELDUNG_OHNE_OPENGL);
            assert_eq!(zeilen[1], format!("werkbank-fenster: {text}"));
        }
    }

    /// The line names the cause and the way out, in ASCII, and promises no way without a window.
    #[test]
    fn die_meldung_nennt_opengl_und_den_ausweg() {
        assert!(MELDUNG_OHNE_OPENGL.starts_with("werkbank-fenster: "));
        assert!(MELDUNG_OHNE_OPENGL.contains("OpenGL 2.0"));
        assert!(
            MELDUNG_OHNE_OPENGL
                .contains("Abhilfe: einen Grafiktreiber mit OpenGL 2.0 installieren.")
        );
        assert!(MELDUNG_OHNE_OPENGL.is_ascii());
        assert!(!MELDUNG_OHNE_OPENGL.contains('\n'));
    }

    /// Another error of eframe stays 1 with one line, and a closed window stays 0 without a line.
    #[test]
    fn ein_anderer_fehler_bleibt_1() {
        let (code, zeilen) = ende(Err(eframe::Error::AppCreation("test: app".into())));
        assert_eq!(code, 1);
        assert_eq!(
            zeilen,
            vec!["werkbank-fenster: app creation error: test: app".to_owned()]
        );
        assert_eq!(ende(Ok(())), (0, Vec::new()));
    }

    /// Code 69 on a console that belongs to this process alone (started from Explorer): the message window.
    #[test]
    fn eigene_konsole_zeigt_69_im_meldungsfenster() {
        assert!(meldungsfenster(69, true, 1));
    }

    /// Code 69 with a console shared with a shell or a script: stderr only, no window.
    #[test]
    fn geteilte_konsole_bleibt_bei_stderr() {
        for prozesse in [2, 3, u32::MAX] {
            assert!(!meldungsfenster(69, true, prozesse), "{prozesse}");
        }
    }

    /// Code 69 with stderr in a file or a pipe (the run of the VM reads it there): no window, whatever the console is.
    #[test]
    fn umgeleitetes_stderr_zeigt_kein_meldungsfenster() {
        for prozesse in [0, 1, 2] {
            assert!(!meldungsfenster(69, false, prozesse), "{prozesse}");
        }
    }

    /// Code 69 with an unknown console (no console, or the call failed: 0): no window.
    #[test]
    fn unbekannte_konsole_zeigt_kein_meldungsfenster() {
        assert!(!meldungsfenster(69, true, 0));
    }

    /// Another code never shows a window, also on a console of its own: 1 (another error of eframe), 0, 2 and 5.
    #[test]
    fn ein_anderer_code_zeigt_kein_meldungsfenster() {
        for code in [0, 1, 2, 5, 68, 70, 74, 76, 79] {
            assert!(!meldungsfenster(code, true, 1), "{code}");
        }
    }

    /// A set variable of glutin ends with 78 and its line; an unset one lets the window go on.
    #[test]
    fn gesetzte_glutin_variable_endet_mit_78() {
        assert_eq!(
            umgebung_pruefen(true),
            Some((UMGEBUNG_OPENGL, MELDUNG_UMGEBUNG_OPENGL))
        );
        assert_eq!(UMGEBUNG_OPENGL, 78);
        assert_eq!(umgebung_pruefen(false), None);
    }

    /// The name is the one glutin 0.32 reads, and the line names it, the cause and the way out, in ASCII on one line.
    #[test]
    fn die_glutin_meldung_nennt_variable_und_ausweg() {
        assert_eq!(GLUTIN_OPENGL_VARIABLE, "GLUTIN_WGL_OPENGL_DLL");
        assert!(MELDUNG_UMGEBUNG_OPENGL.starts_with("werkbank-fenster: "));
        assert!(MELDUNG_UMGEBUNG_OPENGL.contains(GLUTIN_OPENGL_VARIABLE));
        assert!(MELDUNG_UMGEBUNG_OPENGL.contains("Abhilfe: die Variable entfernen."));
        assert!(MELDUNG_UMGEBUNG_OPENGL.is_ascii());
        assert!(!MELDUNG_UMGEBUNG_OPENGL.contains('\n'));
    }

    /// The codes of the local path (75 no service, 77 a refused check) show the window on a console of its own, as 69 does;
    /// shared, redirected or unknown they do not.
    #[test]
    fn die_codes_des_lokalen_wegs_zeigen_das_meldungsfenster() {
        for code in [75, 77] {
            assert!(meldungsfenster(code, true, 1), "{code}");
            assert!(!meldungsfenster(code, true, 2), "{code}");
            assert!(!meldungsfenster(code, false, 1), "{code}");
            assert!(!meldungsfenster(code, true, 0), "{code}");
        }
    }

    /// Code 78 on a console of its own shows the window, as 69 does; shared, redirected or unknown it does not.
    #[test]
    fn code_78_zeigt_das_meldungsfenster_wie_69() {
        assert!(meldungsfenster(78, true, 1));
        assert!(!meldungsfenster(78, true, 2));
        assert!(!meldungsfenster(78, false, 1));
        assert!(!meldungsfenster(78, true, 0));
    }
}
