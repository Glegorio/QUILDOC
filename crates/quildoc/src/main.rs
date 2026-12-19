//! `quildoc` CLI — Interface de linha de comando para inspecionar, editar e converter documentos.

use std::env;
use std::process::ExitCode;

// Paleta roxa oficial da identidade visual do quildoc (ANSI TrueColor 24-bit).
const PURPLE_BRIGHT: &str = "\x1b[38;2;216;180;254m"; // #D8B4FE
const PURPLE_MID: &str = "\x1b[38;2;168;85;247m"; // #A855F7
const PURPLE_DEEP: &str = "\x1b[38;2;124;58;237m"; // #7C3AED
const PURPLE_DARK: &str = "\x1b[38;2;109;40;217m"; // #6D28D9
const WHITE_BOLD: &str = "\x1b[1;38;2;250;245;255m"; // #FAF5FF
const DIM: &str = "\x1b[38;2;161;161;170m";
const GREEN: &str = "\x1b[38;2;134;239;172m";
const RED: &str = "\x1b[38;2;252;165;165m";
const RESET: &str = "\x1b[0m";

fn use_color() -> bool {
    env::var_os("NO_COLOR").is_none()
}

fn paint(code: &str, text: &str) -> String {
    if use_color() {
        format!("{code}{text}{RESET}")
    } else {
        text.to_owned()
    }
}

fn print_banner() {
    let lines: [(&str, &str); 6] = [
        (
            PURPLE_BRIGHT,
            r"  ██████╗ ██╗   ██╗██╗██╗     ██████╗  ██████╗  ██████╗ ",
        ),
        (
            PURPLE_BRIGHT,
            r" ██╔═══██╗██║   ██║██║██║     ██╔══██╗██╔═══██╗██╔════╝ ",
        ),
        (
            PURPLE_MID,
            r" ██║   ██║██║   ██║██║██║     ██║  ██║██║   ██║██║      ",
        ),
        (
            PURPLE_MID,
            r" ██║▄▄ ██║██║   ██║██║██║     ██║  ██║██║   ██║██║      ",
        ),
        (
            PURPLE_DEEP,
            r" ╚██████╔╝╚██████╔╝██║███████╗██████╔╝╚██████╔╝╚██████╗ ",
        ),
        (
            PURPLE_DARK,
            r"  ╚══▀▀═╝  ╚═════╝ ╚═╝╚══════╝╚═════╝  ╚═════╝  ╚═════╝ ",
        ),
    ];

    println!();
    for (color, line) in lines {
        println!("{}", paint(color, line));
    }
    println!(
        "{}",
        paint(
            PURPLE_DEEP,
            " ╭──────────────────────────────────────────────────────────────────╮"
        )
    );
    println!(
        "{}  {}  {}",
        paint(PURPLE_DEEP, " │"),
        paint(
            WHITE_BOLD,
            "Rust Office & Document Exchange   •   DOCX • XLSX • PDF 1.7"
        ),
        paint(PURPLE_DEEP, "   │")
    );
    println!(
        "{}  {}  {}",
        paint(PURPLE_DEEP, " │"),
        paint(
            DIM,
            "Fácil de compreender • Fácil de programar • Fácil de debugar"
        ),
        paint(PURPLE_DEEP, "  │")
    );
    println!(
        "{}",
        paint(
            PURPLE_DEEP,
            " ╰──────────────────────────────────────────────────────────────────╯"
        )
    );
    println!();
}

fn print_help() {
    print_banner();
    println!("  {}", paint(PURPLE_BRIGHT, "USO:"));
    println!("    quildoc <comando> [argumentos]\n");
    println!("  {}", paint(PURPLE_BRIGHT, "COMANDOS:"));
    println!(
        "    {}  {}",
        paint(WHITE_BOLD, "inspect <arquivo.docx>                   "),
        paint(DIM, "Exibe estrutura (summary) e diagnósticos do DOCX")
    );
    println!(
        "    {}  {}",
        paint(WHITE_BOLD, "convert <entrada> <saida>                "),
        paint(
            DIM,
            "Converte .docx/.json para .pdf, .docx, .html, .md ou .json"
        )
    );
    println!(
        "    {}  {}",
        paint(WHITE_BOLD, "to-pdf  <entrada.docx> <saida.pdf>       "),
        paint(DIM, "Converte um arquivo .docx para .pdf")
    );
    println!(
        "    {}  {}",
        paint(WHITE_BOLD, "replace <in.docx> <out.docx> <de> <para> "),
        paint(DIM, "Substitui placeholders no documento .docx")
    );
    println!(
        "    {}  {}",
        paint(WHITE_BOLD, "sheets  <arquivo.xlsx>                   "),
        paint(DIM, "Lista abas, estado e sistema de datas de um .xlsx")
    );
    println!(
        "    {}  {}",
        paint(WHITE_BOLD, "version                                  "),
        paint(DIM, "Exibe versão e módulos compilados")
    );
    println!(
        "    {}  {}",
        paint(WHITE_BOLD, "help                                     "),
        paint(DIM, "Exibe esta tela de ajuda")
    );
    println!();
    println!(
        "  {} {}",
        paint(PURPLE_MID, "Dica:"),
        paint(
            DIM,
            "Importe no seu projeto sem clonar via `cargo add quildoc`"
        )
    );
    println!();
}

fn print_version() {
    print_banner();
    let version = env!("CARGO_PKG_VERSION");
    #[allow(unused_mut)]
    let mut features = vec!["core"];
    #[cfg(feature = "docx")]
    features.push("docx");
    #[cfg(feature = "xlsx")]
    features.push("xlsx");
    #[cfg(feature = "pdf")]
    features.push("pdf");
    #[cfg(feature = "bundled-fonts")]
    features.push("bundled-fonts");
    #[cfg(feature = "serde")]
    features.push("serde");

    println!(
        "  {} v{}",
        paint(PURPLE_BRIGHT, "quildoc"),
        paint(WHITE_BOLD, version)
    );
    println!(
        "  {} {}",
        paint(PURPLE_MID, "Módulos ativos:"),
        features.join(", ")
    );
    println!();
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print_help();
        return ExitCode::SUCCESS;
    };

    match cmd {
        "help" | "-h" | "--help" => {
            print_help();
            ExitCode::SUCCESS
        }
        "version" | "-v" | "--version" => {
            print_version();
            ExitCode::SUCCESS
        }
        "inspect" => run_inspect(&args[1..]),
        "convert" => run_convert(&args[1..]),
        "to-pdf" => run_to_pdf(&args[1..]),
        "replace" => run_replace(&args[1..]),
        "sheets" => run_sheets(&args[1..]),
        other => {
            eprintln!(
                "{} Comando desconhecido: '{other}'. Use `quildoc help`.",
                paint(RED, "Erro:")
            );
            ExitCode::FAILURE
        }
    }
}

fn run_convert(args: &[String]) -> ExitCode {
    if args.len() < 2 {
        eprintln!(
            "{} Informe entrada e saída: `quildoc convert <entrada.docx|json> <saida.pdf|docx|html|md|json>`",
            paint(RED, "Uso:")
        );
        return ExitCode::FAILURE;
    }
    let (input, output_path) = (&args[0], &args[1]);

    let doc = match quildoc::open(input) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("{} {err}", paint(RED, "Erro ao abrir:"));
            return ExitCode::FAILURE;
        }
    };

    match quildoc::save(&doc, output_path) {
        Ok(()) => {
            println!(
                "{} '{}' → '{}'",
                paint(GREEN, "Convertido com sucesso:"),
                input,
                output_path
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{} {err}", paint(RED, "Erro ao salvar:"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(feature = "docx")]
fn run_inspect(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!(
            "{} Informe o caminho: `quildoc inspect <arquivo.docx>`",
            paint(RED, "Uso:")
        );
        return ExitCode::FAILURE;
    };

    match quildoc::ooxml::DocxReader::open(path) {
        Ok(output) => {
            print_banner();
            println!("  {} {path}\n", paint(PURPLE_BRIGHT, "Arquivo:"));
            println!("{}", output.document.summary());
            if !output.diagnostics.is_empty() {
                println!("  {}", paint(PURPLE_MID, "Diagnósticos:"));
                for diag in &output.diagnostics {
                    println!("    • {diag}");
                }
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{} {err}", paint(RED, "Erro ao ler DOCX:"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "docx"))]
fn run_inspect(_args: &[String]) -> ExitCode {
    eprintln!(
        "{} Feature `docx` não está habilitada nesta compilação.",
        paint(RED, "Indisponível:")
    );
    ExitCode::FAILURE
}

#[cfg(all(feature = "docx", feature = "pdf"))]
fn run_to_pdf(args: &[String]) -> ExitCode {
    if args.len() < 2 {
        eprintln!(
            "{} Informe entrada e saída: `quildoc to-pdf <entrada.docx> <saida.pdf>`",
            paint(RED, "Uso:")
        );
        return ExitCode::FAILURE;
    }
    let input = &args[0];
    let output_path = &args[1];

    let doc = match quildoc::read_docx(input) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("{} {err}", paint(RED, "Erro ao ler DOCX:"));
            return ExitCode::FAILURE;
        }
    };

    match quildoc::write_pdf_default(&doc, output_path) {
        Ok(()) => {
            println!(
                "{} '{}' → '{}'",
                paint(GREEN, "PDF gerado com sucesso:"),
                input,
                output_path
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{} {err}", paint(RED, "Erro ao gerar PDF:"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(all(feature = "docx", feature = "pdf")))]
fn run_to_pdf(_args: &[String]) -> ExitCode {
    eprintln!(
        "{} Features `docx` e `pdf` precisam estar habilitadas.",
        paint(RED, "Indisponível:")
    );
    ExitCode::FAILURE
}

#[cfg(feature = "docx")]
fn run_replace(args: &[String]) -> ExitCode {
    if args.len() < 4 {
        eprintln!(
            "{} `quildoc replace <entrada.docx> <saida.docx> <alvo> <valor>`",
            paint(RED, "Uso:")
        );
        return ExitCode::FAILURE;
    }
    let (input, output_path, pattern, replacement) = (&args[0], &args[1], &args[2], &args[3]);

    let mut doc = match quildoc::read_docx(input) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("{} {err}", paint(RED, "Erro ao ler DOCX:"));
            return ExitCode::FAILURE;
        }
    };

    let count = doc.replace_text(pattern, replacement);
    match quildoc::write_docx(&doc, output_path) {
        Ok(()) => {
            println!(
                "{} {count} ocorrência(s) substituída(s) em '{output_path}'.",
                paint(GREEN, "Concluído:")
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{} {err}", paint(RED, "Erro ao salvar DOCX:"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "docx"))]
fn run_replace(_args: &[String]) -> ExitCode {
    eprintln!(
        "{} Feature `docx` não está habilitada nesta compilação.",
        paint(RED, "Indisponível:")
    );
    ExitCode::FAILURE
}

#[cfg(feature = "xlsx")]
fn run_sheets(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!(
            "{} Informe o caminho: `quildoc sheets <arquivo.xlsx>`",
            paint(RED, "Uso:")
        );
        return ExitCode::FAILURE;
    };

    match quildoc::open_xlsx(path) {
        Ok(wb) => {
            print_banner();
            println!(
                "  {} {path}  ({:?})\n",
                paint(PURPLE_BRIGHT, "Planilha:"),
                wb.date_system()
            );
            for (idx, sheet) in wb.sheets().iter().enumerate() {
                println!(
                    "    [{}] {}  {}  ({})",
                    idx + 1,
                    paint(WHITE_BOLD, &sheet.name),
                    paint(DIM, &format!("{:?}", sheet.state)),
                    sheet.path
                );
            }
            println!();
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{} {err}", paint(RED, "Erro ao ler XLSX:"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "xlsx"))]
fn run_sheets(_args: &[String]) -> ExitCode {
    eprintln!(
        "{} Feature `xlsx` não está habilitada nesta compilação.",
        paint(RED, "Indisponível:")
    );
    ExitCode::FAILURE
}
